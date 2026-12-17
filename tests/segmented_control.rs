use glory::render::{Event, Navigation, Orientation, Props, Role};
use glory::ui::App;
use sapid::{segment, segmented_control};
#[test]
fn segmented_control_reuses_native_radio_selection_and_preserves_custom_classes() {
    let app = App::memory();
    let first = app.scope().cage(None);
    let second = app.scope().cage(None);
    let root = app.scope().cage(None);
    let value = app.scope().cage("monthly".to_owned());
    app.mount(
        segmented_control("billing")
            .label("Billing")
            .node_ref(root)
            .class("custom-group")
            .value(value)
            .segments([
                segment("monthly")
                    .label("Monthly")
                    .class("custom-segment")
                    .node_ref(first),
                segment("yearly").label("Yearly").node_ref(second),
            ]),
    )
    .unwrap();
    let first = first.get().unwrap();
    let second = second.get().unwrap();
    let root = root.get().unwrap();
    assert_eq!(
        app.tree().node(root).unwrap().descriptor.view().role,
        Some(Role::RadioGroup)
    );
    let classes = app
        .tree()
        .node(root)
        .unwrap()
        .descriptor
        .view()
        .classes
        .clone();
    assert!(
        classes
            .iter()
            .any(|class| class == "sapid-segmented-control")
            && classes.iter().any(|class| class == "custom-group")
    );
    let classes = app
        .tree()
        .node(first)
        .unwrap()
        .descriptor
        .view()
        .classes
        .clone();
    assert!(
        classes.iter().any(|class| class == "sapid-segment")
            && classes.iter().any(|class| class == "custom-segment")
    );
    assert_eq!(
        app.tree()
            .node(root)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .navigation,
        Some(Orientation::Horizontal)
    );
    app.dispatch(second, Event::CheckedChanged(true)).unwrap();
    assert_eq!(value.get(), "monthly");
    assert!(
        matches!(&app.tree().node(first).unwrap().descriptor.view().props.clone(),Props::Check(check) if check.checked)
    );
    assert!(
        matches!(&app.tree().node(second).unwrap().descriptor.view().props.clone(),Props::Check(check) if !check.checked)
    );
    app.dispatch(
        first,
        Event::Navigate {
            from: first,
            command: Navigation::Next,
        },
    )
    .unwrap();
    assert_eq!(value.get(), "monthly");
}
#[test]
fn segmented_local_selection_and_ssr_use_values_without_tab_panels() {
    let snapshot = glory::ssr::snapshot_with(|_| {
        segmented_control("period")
            .default_value("month")
            .segments([
                segment("month").label("Monthly"),
                segment("year").label("Yearly"),
            ])
    })
    .unwrap();
    assert!(snapshot.html.contains("role=\"radiogroup\""));
    assert_eq!(snapshot.html.matches("type=\"radio\"").count(), 2);
    assert!(!snapshot.html.contains("tabpanel") && !snapshot.html.contains("tablist"));
    let app = App::memory();
    let second = app.scope().cage(None);
    app.mount(
        segmented_control("period")
            .default_value("month")
            .segments([
                segment("month").label("Monthly"),
                segment("year").label("Yearly").node_ref(second),
            ]),
    )
    .unwrap();
    let second = second.get().unwrap();
    app.dispatch(second, Event::CheckedChanged(true)).unwrap();
    assert!(
        matches!(&app.tree().node(second).unwrap().descriptor.view().props.clone(),Props::Check(check) if check.checked)
    );
    app.clear().unwrap();
    assert_eq!(app.stats().nodes, 0);
    assert_eq!(app.stats().handlers, 0);
}

#[test]
fn segmented_indicator_uses_track_percentages_so_ancestor_scale_cancels_out() {
    use glory::render::{
        Action, ApplyError, Capabilities, Error, Input, Mutation, NodeId, Query, QueryToken,
        QueryValue, Receipt, Rect, Render, memory::Memory,
    };
    use glory::style::Length;
    use std::{cell::RefCell, rc::Rc};

    struct ScaledHost {
        memory: Memory,
        inputs: RefCell<Vec<Input>>,
        scale_x: f64,
        scale_y: f64,
    }
    impl Render for ScaledHost {
        fn style_profile(&self) -> glory::style::Profile {
            glory::style::Profile::RECORD
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities {
                measure: true,
                ..Default::default()
            }
        }
        fn apply(&mut self, mutations: &[Mutation]) -> Result<Receipt, ApplyError> {
            self.memory.apply(mutations)
        }
        fn request(&mut self, query: Query, token: QueryToken) -> Result<(), Error> {
            let node = self.memory.node(query.node())?;
            let applied = self.memory.receipt().applied;
            let classes = &node.descriptor.view().classes;
            let rect = if classes.iter().any(|c| c == "sapid-radio-group-items") {
                Rect {
                    x: 120.,
                    y: 40.,
                    width: 200. * self.scale_x,
                    height: 40. * self.scale_y,
                }
            } else {
                Rect {
                    x: 120. + 70. * self.scale_x,
                    y: 40. + 4. * self.scale_y,
                    width: 60. * self.scale_x,
                    height: 32. * self.scale_y,
                }
            };
            self.inputs.borrow_mut().push(Input::Response {
                token,
                applied,
                result: Ok(QueryValue::Bounds(rect)),
            });
            Ok(())
        }
        fn action(&mut self, _: Action) -> Result<(), Error> {
            Ok(())
        }
        fn drain(&mut self, out: &mut Vec<Input>) {
            out.append(&mut self.inputs.borrow_mut());
        }
    }

    let executor = Rc::new(glory::core::executor::Executor::new(8));
    let app = App::with_host(executor.clone(), |runtime| ScaledHost {
        memory: Memory::new(runtime),
        inputs: RefCell::new(Vec::new()),
        scale_x: 0.91,
        scale_y: 0.88,
    });
    app.mount(segmented_control("size").default_value("medium").segments([
        segment("small").label("Small"),
        segment("medium").label("Medium"),
        segment("large").label("Large"),
    ]))
    .unwrap();
    for _ in 0..8 {
        while executor.poll_one() {}
        app.pump().unwrap();
    }
    let tree = app.tree();
    let mut stack: Vec<NodeId> = tree.roots().to_vec();
    let mut indicator = None;
    while let Some(id) = stack.pop() {
        let node = tree.node(id).unwrap();
        if node
            .descriptor
            .view()
            .classes
            .iter()
            .any(|class| class == "sapid-segment-indicator")
        {
            indicator = Some(node.descriptor.view());
            break;
        }
        stack.extend(node.children.iter().copied());
    }
    let view = indicator.expect("segmented control should mount an indicator");
    assert!(view.classes.iter().any(|c| c == "is-positioned"));
    let assert_percent = |actual: Option<Length>, expected: f64| match actual {
        Some(Length::Percent(value)) => assert!(
            (value - expected).abs() < 1e-9,
            "expected {expected}%, got {value}%"
        ),
        other => panic!("expected Length::Percent({expected}), got {other:?}"),
    };
    assert_percent(view.style.get_left(), 35.0);
    assert_percent(view.style.get_top(), 10.0);
    assert_percent(view.style.get_width(), 30.0);
    assert_percent(view.style.get_height(), 80.0);
}
