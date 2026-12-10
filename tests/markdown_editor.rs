#![cfg(feature = "markdown")]
use glory::render::{Event, Props};
use glory::ui::App;
use sapid::{MarkdownMode, markdown_editor};

#[test]
fn independent_renders_keep_editor_ids_stable_and_distinct() {
    let page = || glory::ui::view().fill((markdown_editor(), markdown_editor()));
    let html = glory::ssr::snapshot(page()).unwrap().html;
    assert_eq!(html, glory::ssr::snapshot(page()).unwrap().html);
    let attrs = |name: &str| -> Vec<&str> {
        html.split(&format!(" {name}=\""))
            .skip(1)
            .map(|rest| rest.split_once('"').unwrap().0)
            .collect()
    };
    let ids = attrs("id");
    assert_eq!(
        ids.len(),
        ids.iter().collect::<std::collections::HashSet<_>>().len()
    );
    let controls = attrs("aria-controls");
    assert!(
        controls
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            >= 2
    );
    assert!(controls.iter().all(|target| ids.contains(target)));

    let app = |key| {
        glory::ssr::snapshot(markdown_editor().namespace(key))
            .unwrap()
            .html
    };
    let left = app("left");
    assert_eq!(left, app("left"));
    assert!(left.contains("markdown-key-left-insert"));
    assert!(app("right").contains("markdown-key-right-insert"));
    assert!(glory::ssr::snapshot(markdown_editor().namespace("")).is_err());
    assert!(glory::ssr::snapshot(markdown_editor().namespace("a".repeat(44))).is_ok());
    assert!(glory::ssr::snapshot(markdown_editor().namespace("a".repeat(45))).is_err());
}

fn find_input(app: &App) -> glory::render::NodeId {
    let tree = app.tree();
    let mut pending = tree.roots().to_vec();
    while let Some(id) = pending.pop() {
        let node = tree.node(id).unwrap();
        if matches!(node.descriptor.view().props, Props::Input(_)) {
            return id;
        }
        pending.extend(node.children.iter().copied());
    }
    panic!("missing source input");
}

#[test]
fn modes_keep_the_source_node_and_exact_markdown_value() {
    let app = App::memory();
    let scope = app.scope();
    let original = "# Hello  \n\n- [ ] Task\n\n:::custom\nuntouched\n:::\n";
    let value = scope.cage(original.to_owned());
    let mode = scope.cage(MarkdownMode::Source);
    let controller = scope.cage(None);
    app.mount(
        markdown_editor()
            .value(value)
            .mode(mode)
            .controller_ref(controller),
    )
    .unwrap();
    let node = find_input(&app);
    for next in [
        MarkdownMode::Preview,
        MarkdownMode::Live,
        MarkdownMode::Source,
    ] {
        mode.revise(|mode| *mode = next);
        app.flush().unwrap();
        assert_eq!(find_input(&app), node);
        assert_eq!(value.get(), original);
    }
    let tree = app.tree();
    let Props::Input(input) = tree.node(node).unwrap().descriptor.view().props else {
        panic!()
    };
    assert_eq!(input.value, original);
    drop(tree);
    app.clear().unwrap();
    assert!(controller.get().is_none());
}

#[test]
fn controlled_edits_are_proposals_and_uncontrolled_edits_are_accepted() {
    for controlled in [false, true] {
        let app = App::memory();
        let value = app.scope().cage("initial".to_owned());
        let proposals = app.scope().cage(Vec::new());
        let editor = markdown_editor()
            .default_value("initial")
            .on_value_change(move |next| proposals.revise(|values| values.push(next)));
        app.mount(if controlled {
            editor.value(value)
        } else {
            editor
        })
        .unwrap();
        let node = find_input(&app);
        let revision = {
            let tree = app.tree();
            let Props::Input(input) = tree.node(node).unwrap().descriptor.view().props else {
                panic!()
            };
            input.revision
        };
        app.dispatch(
            node,
            Event::ValueChanged {
                value: "changed".into(),
                composing: false,
                revision,
            },
        )
        .unwrap();
        let tree = app.tree();
        let Props::Input(input) = tree.node(node).unwrap().descriptor.view().props else {
            panic!()
        };
        assert_eq!(input.value, if controlled { "initial" } else { "changed" });
        assert_eq!(proposals.get(), vec!["changed".to_owned()]);
    }
}

#[test]
fn reactive_labels_keep_the_input_and_unstyled_reaches_the_insert_trigger() {
    let app = App::memory();
    let label = app.scope().cage("Source".to_owned());
    let value = app.scope().cage("# Draft\n\n中文😀".to_owned());
    app.mount(
        markdown_editor()
            .unstyled()
            .value(value)
            .label("Source", label),
    )
    .unwrap();
    let source = find_input(&app);
    label.revise(|label| *label = "源码".into());
    app.flush().unwrap();
    assert_eq!(find_input(&app), source);
    assert_eq!(value.get(), "# Draft\n\n中文😀");
    let tree = app.tree();
    let mut pending = tree.roots().to_vec();
    let mut translated = false;
    let mut insert_unstyled = false;
    while let Some(id) = pending.pop() {
        let node = tree.node(id).unwrap();
        if let Props::Button(button) = node.descriptor.view().props {
            translated |= button.label == "源码";
            if button.label == "Insert" {
                insert_unstyled = node
                    .descriptor
                    .view()
                    .classes
                    .iter()
                    .any(|class| class == "sapid-unstyled");
            }
        }
        pending.extend(node.children.iter().copied());
    }
    assert!(translated && insert_unstyled);
}

#[test]
fn hidden_preview_waits_for_the_latest_source() {
    let app = App::memory();
    let scope = app.scope();
    let mode = scope.cage(MarkdownMode::Source);
    let value = scope.cage(String::from("initial"));
    let rendered = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = rendered.clone();
    app.mount(
        markdown_editor()
            .mode(mode)
            .value(value)
            .render_preview(move |text| {
                seen.borrow_mut().push(text.clone());
                Box::new(glory::ui::text().content(text))
            }),
    )
    .unwrap();
    let editor = find_input(&app);
    let edit = |text: &str| {
        value.revise(|v| *v = text.into());
        app.flush().unwrap();
    };
    let switch = |next| {
        mode.revise(|m| *m = next);
        app.flush().unwrap();
    };
    edit("first");
    edit("second");
    assert!(rendered.borrow().is_empty());
    switch(MarkdownMode::Preview);
    switch(MarkdownMode::Live);
    edit("third");
    switch(MarkdownMode::Source);
    switch(MarkdownMode::Live);
    switch(MarkdownMode::Source);
    edit("fourth");
    edit("last");
    assert_eq!(&*rendered.borrow(), &["second", "third"]);
    switch(MarkdownMode::Live);
    assert_eq!(&*rendered.borrow(), &["second", "third", "last"]);
    assert_eq!(find_input(&app), editor);
}
