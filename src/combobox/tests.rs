use super::*;
use glory::render::{InputProps, NodeId};
use glory::ui::App;
struct QueuedHost {
    memory: glory::render::memory::Memory,
    input: Rc<std::cell::RefCell<Vec<glory::render::Input>>>,
}
impl glory::render::Render for QueuedHost {
    fn style_profile(&self) -> glory::style::Profile {
        glory::style::Profile::RECORD
    }
    fn capabilities(&self) -> glory::render::Capabilities {
        glory::render::Capabilities::default()
    }
    fn apply(
        &mut self,
        mutations: &[glory::render::Mutation],
    ) -> std::result::Result<glory::render::Receipt, glory::render::ApplyError> {
        self.memory.apply(mutations)
    }
    fn request(
        &mut self,
        query: glory::render::Query,
        token: glory::render::QueryToken,
    ) -> std::result::Result<(), glory::render::Error> {
        self.memory.request(query, token)
    }
    fn drain(&mut self, inputs: &mut Vec<glory::render::Input>) {
        inputs.append(&mut self.input.borrow_mut());
        self.memory.drain(inputs);
    }
}
fn queued() -> (App, Rc<std::cell::RefCell<Vec<glory::render::Input>>>) {
    let input = Rc::new(std::cell::RefCell::new(Vec::new()));
    let queue = input.clone();
    (
        App::new(move |runtime| QueuedHost {
            memory: glory::render::memory::Memory::new(runtime),
            input: queue,
        }),
        input,
    )
}
fn nodes(app: &App) -> Vec<NodeId> {
    let tree = app.tree();
    let mut pending = tree.roots().to_vec();
    let mut nodes = Vec::new();
    while let Some(id) = pending.pop() {
        nodes.push(id);
        pending.extend(tree.node(id).unwrap().children.iter().copied());
    }
    nodes
}
fn editor(app: &App) -> NodeId {
    nodes(app)
        .into_iter()
        .find(|id| {
            matches!(
                app.tree().node(*id).unwrap().descriptor.view().props,
                Props::Input(_)
            )
        })
        .unwrap()
}
fn input(app: &App) -> InputProps {
    let tree = app.tree();
    let node = editor(app);
    let Props::Input(value) = tree.node(node).unwrap().descriptor.view().props else {
        panic!()
    };
    value.clone()
}
fn option(app: &App, label: &str) -> NodeId {
    nodes(app).into_iter().find(|id| matches!(app.tree().node(*id).unwrap().descriptor.view().props, Props::Button(value) if value.label == label)).unwrap()
}
fn selected(app: &App, label: &str) -> bool {
    app.tree()
        .node(option(app, label))
        .unwrap()
        .descriptor
        .view()
        .semantics
        .as_ref()
        .unwrap()
        .selected
        == Some(true)
}
fn edit(app: &App, value: &str, composing: bool) {
    let editor = editor(app);
    app.dispatch(
        editor,
        Event::ValueChanged {
            value: value.into(),
            composing,
            revision: input(app).revision,
        },
    )
    .unwrap();
}
fn choices() -> Combobox {
    combobox("edit-choice").label("Editable choice").options([
        crate::select_option("a", "Alpha"),
        crate::select_option("b", "Bravo"),
        crate::select_option("c", "Branch"),
        crate::select_option("d", "Blocked").disabled(true),
    ])
}
#[test]
fn virtual_window_preserves_the_active_reference_and_navigates_the_full_result() {
    for kind in 0..3 {
        let app = App::memory();
        let widget = combobox("catalog")
            .virtualized(true)
            .default_open(true)
            .options((0..300).map(|i| {
                crate::select_option(format!("key-{i}"), format!("Entry {i}")).disabled(i == 299)
            }));
        let widget = match kind {
            1 => widget.autocomplete(),
            2 => widget.multiple(),
            _ => widget,
        };
        app.mount(widget).unwrap();
        let input_id = editor(&app);
        let count = || {
            nodes(&app)
                .into_iter()
                .filter(|id| {
                    app.tree()
                        .node(*id)
                        .unwrap()
                        .descriptor
                        .view()
                        .semantics
                        .as_ref()
                        .is_some_and(|s| s.option.is_some())
                })
                .count()
        };
        let panel = nodes(&app)
            .into_iter()
            .find(|id| app.tree().node(*id).unwrap().descriptor.view().role == Some(Role::Listbox))
            .unwrap();
        assert!(count() < 20);
        let first = option(&app, "Entry 0");
        app.dispatch(
            panel,
            Event::Scroll {
                x: 0.,
                y: 4000.,
                viewport: glory::render::Rect {
                    x: 0.,
                    y: 0.,
                    width: 300.,
                    height: 280.,
                },
                ack: None,
            },
        )
        .unwrap();
        assert!(count() < 20);
        assert_eq!(
            app.tree().resolve_active_descendant(input_id).unwrap(),
            Some(first)
        );
        for (command, label) in [
            (ChoiceCommand::Last, "Entry 298"),
            (ChoiceCommand::Next, "Entry 0"),
        ] {
            app.dispatch(
                input_id,
                Event::Choice {
                    from: input_id,
                    command,
                },
            )
            .unwrap();
            assert_eq!(
                app.tree().resolve_active_descendant(input_id).unwrap(),
                Some(option(&app, label))
            );
        }
        edit(&app, "Entry 25", false);
        app.dispatch(
            input_id,
            Event::Choice {
                from: input_id,
                command: ChoiceCommand::Last,
            },
        )
        .unwrap();
        assert_eq!(
            app.tree().resolve_active_descendant(input_id).unwrap(),
            Some(option(&app, "Entry 259"))
        );
        app.clear().unwrap();
        assert_eq!(app.stats().nodes, 0);
    }
}

#[test]
fn passive_option_content_preserves_names_filtering_and_editor_identity_in_all_three_kinds() {
    for kind in 0..3 {
        let app = App::memory();
        let mut widget = combobox("content-row")
            .options([
                crate::select_option("glory", "Glory"),
                crate::select_option("rust", "Rust"),
            ])
            .option_content(
                "glory",
                crate::SelectOptionContent::default()
                    .leading("G")
                    .description("UI framework")
                    .trailing("Stable"),
            );
        widget = match kind {
            1 => widget.autocomplete(),
            2 => widget.multiple(),
            _ => widget,
        };
        app.mount(widget).unwrap();
        let editor_id = editor(&app);
        let option = nodes(&app)
            .into_iter()
            .find(|id| {
                app.tree()
                    .node(*id)
                    .unwrap()
                    .descriptor
                    .view()
                    .name
                    .as_deref()
                    == Some("Glory")
            })
            .unwrap();
        let count = app.tree().len();
        edit(&app, "framework", false);
        assert!(
            app.tree()
                .node(option)
                .unwrap()
                .descriptor
                .view()
                .semantics
                .as_ref()
                .unwrap()
                .hidden,
            "adornments must not change label-based matching"
        );
        edit(&app, "Glo", false);
        assert!(
            !app.tree()
                .node(option)
                .unwrap()
                .descriptor
                .view()
                .semantics
                .as_ref()
                .unwrap()
                .hidden
        );
        assert_eq!(editor(&app), editor_id);
        assert_eq!(app.tree().len(), count);
        app.dispatch(option, Event::Activate).unwrap();
        assert_eq!(
            app.tree()
                .node(option)
                .unwrap()
                .descriptor
                .view()
                .name
                .as_deref(),
            Some("Glory")
        );
        app.clear().unwrap();
        assert_eq!(app.stats().nodes, 0);
        assert_eq!(app.runtime_stats().tasks, 0);
    }
}

#[test]
fn multi_proxy_uses_document_order_without_reordering_accepted_tokens_or_business_values() {
    let app = App::memory();
    let values = app.scope().cage(vec!["b".to_owned(), "a".to_owned()]);
    let reference = app.scope().cage(None);
    app.mount(
        crate::field("ordered-proxy")
            .label("Picked letters")
            .control(move |field| {
                crate::multi_select("ordered-proxy-choice")
                    .field(field)
                    .node_ref(reference)
                    .value(values)
                    .options([
                        crate::select_option("a", "Alpha"),
                        crate::select_option("b", "Beta"),
                    ])
            }),
    )
    .unwrap();
    let editor = reference.get().unwrap();
    let selected = nodes(&app)
        .into_iter()
        .find(|id| {
            matches!(
                app.tree().node(*id).unwrap().descriptor.view().props,
                Props::Select(_)
            )
        })
        .unwrap();
    for next in [
        vec!["b".to_owned(), "a".to_owned()],
        vec!["a".to_owned(), "b".to_owned()],
    ] {
        values.revise(|old| *old = next.clone());
        app.flush().unwrap();
        assert_eq!(values.get(), next);
        assert_eq!(reference.get(), Some(editor));
        assert!(
            matches!(app.tree().node(selected).unwrap().descriptor.view().props,Props::Select(p)if p.selection.keys.iter().map(|k|k.as_str()).collect::<Vec<_>>()==["a","b"])
        );
    }
    app.clear().unwrap();
    assert_eq!(app.stats().nodes, 0);
}
#[test]
fn multiple_disclosure_opens_through_the_shared_controller_and_coalesces_its_focus_proposal() {
    let app = App::memory();
    let open = app.scope().cage(false);
    let requests = app.scope().cage(0);
    app.mount(
        combobox("disclosure-policy")
            .multiple()
            .open(open)
            .on_open_change(move |_| requests.revise(|v| *v += 1))
            .option(crate::select_option("rust", "Rust")),
    )
    .unwrap();
    let editor = editor(&app);
    let disclosure = nodes(&app)
        .into_iter()
        .find(|id| {
            app.tree()
                .node(*id)
                .unwrap()
                .descriptor
                .view()
                .classes
                .iter()
                .any(|c| c == "sapid-multi-select-disclosure")
        })
        .unwrap();
    {
        let tree = app.tree();
        let a = tree.node(disclosure).unwrap().descriptor.view();
        let b = tree.node(editor).unwrap().descriptor.view();
        assert_eq!(
            a.semantics.as_ref().unwrap().controls,
            b.semantics.as_ref().unwrap().controls
        );
        assert_eq!(a.focus, FocusMode::Programmatic);
    }
    app.dispatch(disclosure, Event::Activate).unwrap();
    assert_eq!(requests.get(), 1);
    assert!(!open.get());
    app.dispatch(editor, Event::FocusChanged(true)).unwrap();
    assert_eq!(
        requests.get(),
        1,
        "the focus caused by this action must not repeat a refused open proposal"
    );
    app.dispatch(editor, Event::FocusChanged(false)).unwrap();
    app.dispatch(editor, Event::FocusChanged(true)).unwrap();
    assert_eq!(
        requests.get(),
        2,
        "an independent later focus still proposes opening"
    );
    open.revise(|v| *v = true);
    app.flush().unwrap();
    assert_eq!(
        app.tree()
            .node(disclosure)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .expanded,
        Some(true)
    );
    app.clear().unwrap();
    assert_eq!(app.stats().nodes, 0);
}
#[test]
fn multiple_disclosure_rechecks_current_availability_and_composition() {
    let app = App::memory();
    let enabled = app.scope().cage(true);
    let requests = app.scope().cage(0);
    app.mount(
        combobox("disclosure-current")
            .multiple()
            .enabled(enabled)
            .on_open_change(move |_| requests.revise(|v| *v += 1))
            .option(crate::select_option("rust", "Rust")),
    )
    .unwrap();
    let editor = editor(&app);
    let disclosure = nodes(&app)
        .into_iter()
        .find(|id| {
            app.tree()
                .node(*id)
                .unwrap()
                .descriptor
                .view()
                .classes
                .iter()
                .any(|c| c == "sapid-multi-select-disclosure")
        })
        .unwrap();
    app.scope()
        .batch(|| {
            enabled.revise(|v| *v = false);
            app.dispatch(disclosure, Event::Activate).unwrap();
        })
        .unwrap();
    assert_eq!(requests.get(), 0);
    enabled.revise(|v| *v = true);
    app.flush().unwrap();
    app.dispatch(editor, Event::Composition { active: true })
        .unwrap();
    app.dispatch(disclosure, Event::Activate).unwrap();
    assert_eq!(requests.get(), 0);
    app.clear().unwrap();
    assert!(
        app.mount(
            combobox("bad-disclosure")
                .multiple()
                .disclosure_label(" ".into())
        )
        .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
}
#[test]
fn maximum_embellished_rows_fit_with_all_options_and_overflow_rejects_before_nodes() {
    for count in [MAX_CUSTOM_OPTION_ROWS, MAX_CUSTOM_OPTION_ROWS + 1] {
        let app = App::memory();
        let mut widget = combobox("max-content").options(
            (0..1024).map(|i| crate::select_option(format!("o{i}"), format!("Option {i}"))),
        );
        for i in 0..count {
            widget = widget.option_content(
                format!("o{i}"),
                crate::SelectOptionContent::default()
                    .leading("L")
                    .description("Description")
                    .trailing("R"),
            );
        }
        let result = app.mount(widget);
        if count == MAX_CUSTOM_OPTION_ROWS {
            result.unwrap();
            assert!(app.tree().len() < 4096);
            app.clear().unwrap();
        } else {
            assert!(result.is_err());
        }
        assert_eq!(app.stats().nodes, 0);
    }
}
#[test]
fn unstyled_options_keep_passive_row_layout() {
    let app = App::memory();
    app.mount(
        combobox("unstyled-content")
            .unstyled()
            .default_open(true)
            .option(crate::select_option("rust", "Rust"))
            .option_content("rust", crate::SelectOptionContent::default().leading("R")),
    )
    .unwrap();
    let tree = app.tree();
    let id = nodes(&app)
        .into_iter()
        .find(|id| {
            tree.node(*id)
                .unwrap()
                .descriptor
                .view()
                .classes
                .iter()
                .any(|class| class == "sapid-combobox-option")
        })
        .unwrap();
    let descriptor = tree.node(id).unwrap().descriptor.view();
    assert_eq!(
        descriptor.style.get_display(),
        Some(glory::style::Display::Flex)
    );
    assert_eq!(descriptor.style.get_gap(), Some(8.));
    assert_eq!(descriptor.style.get_background(), None);
}

#[test]
fn passive_content_rejects_unknown_keys_and_unbounded_text_before_nodes() {
    for (key, text) in [
        ("missing", "Description".to_owned()),
        ("glory", "x".repeat(257)),
        ("glory", "two\nlines".to_owned()),
    ] {
        let app = App::memory();
        assert!(
            app.mount(
                combobox("content-budget")
                    .option(crate::select_option("glory", "Glory"))
                    .option_content(key, crate::SelectOptionContent::default().description(text))
            )
            .is_err()
        );
        assert_eq!(app.stats().nodes, 0);
    }
}
#[test]
fn editing_filters_real_options_and_keeps_input_activity_and_selection_separate() {
    let app = App::memory();
    app.mount(choices().default_value(Some("a".into())))
        .unwrap();
    assert_eq!(input(&app).value, "Alpha");
    edit(&app, "br", false);
    let editor = editor(&app);
    assert!(!selected(&app, "Alpha"));
    assert!(!app.tree().active(option(&app, "Alpha")));
    assert!(app.tree().active(option(&app, "Bravo")));
    assert_eq!(
        app.tree().resolve_active_descendant(editor).unwrap(),
        Some(option(&app, "Bravo"))
    );
    app.dispatch(
        editor,
        Event::Choice {
            from: editor,
            command: ChoiceCommand::Next,
        },
    )
    .unwrap();
    assert_eq!(
        app.tree().resolve_active_descendant(editor).unwrap(),
        Some(option(&app, "Branch"))
    );
    app.dispatch(
        editor,
        Event::Choice {
            from: editor,
            command: ChoiceCommand::Commit,
        },
    )
    .unwrap();
    assert_eq!(input(&app).value, "Branch");
    assert!(selected(&app, "Branch"));
    assert_eq!(app.tree().resolve_active_descendant(editor).unwrap(), None);
}
#[test]
fn composition_freezes_filter_navigation_selection_and_controlled_reconciliation_until_end() {
    let app = App::memory();
    let search = app.scope().cage("Alpha".to_owned());
    app.mount(
        choices()
            .search(search)
            .default_value(Some("a".into()))
            .default_open(true)
            .on_search_change(move |value| search.revise(|current| *current = value)),
    )
    .unwrap();
    let editor = editor(&app);
    let before = input(&app);
    app.dispatch(editor, Event::Composition { active: true })
        .unwrap();
    edit(&app, "ni", true);
    assert_eq!(search.get(), "ni");
    assert_eq!(input(&app), before);
    assert!(selected(&app, "Alpha"));
    assert!(app.tree().active(option(&app, "Bravo")));
    app.dispatch(
        editor,
        Event::Choice {
            from: editor,
            command: ChoiceCommand::Next,
        },
    )
    .unwrap();
    app.dispatch(option(&app, "Bravo"), Event::Activate)
        .unwrap();
    assert!(selected(&app, "Alpha"));
    assert_eq!(input(&app), before);
    app.dispatch(editor, Event::Composition { active: false })
        .unwrap();
    assert_eq!(input(&app).value, "ni");
    assert!(!selected(&app, "Alpha"));
    assert!(!app.tree().active(option(&app, "Bravo")));
    assert_eq!(app.tree().resolve_active_descendant(editor).unwrap(), None);
}
#[test]
fn controlled_rejected_search_value_and_open_are_not_overwritten_by_native_proposals() {
    let app = App::memory();
    let search = app.scope().cage("Alpha".to_owned());
    let value = app.scope().cage(Some("a".to_owned()));
    let open = app.scope().cage(false);
    app.mount(choices().search(search).value(value).open(open))
        .unwrap();
    let revision = input(&app).revision;
    edit(&app, "Br", false);
    assert_eq!(input(&app).value, "Alpha");
    assert!(input(&app).revision > revision);
    assert_eq!(search.get(), "Alpha");
    assert_eq!(value.get(), Some("a".into()));
    assert!(!open.get());
    assert_eq!(
        app.tree().resolve_active_descendant(editor(&app)).unwrap(),
        None
    );
    open.revise(|value| *value = true);
    app.flush().unwrap();
    app.dispatch(option(&app, "Bravo"), Event::Activate)
        .unwrap();
    assert!(selected(&app, "Alpha"));
    assert_eq!(input(&app).value, "Alpha");
    assert_eq!(value.get(), Some("a".into()));
    assert!(open.get());
}
#[test]
fn field_proxy_submits_selected_business_value_and_real_input_retains_editing_semantics() {
    let snapshot = glory::ssr::snapshot(
        crate::field("editable-plan")
            .label("Plan")
            .description("Search plans")
            .required(true)
            .form_name("plan")
            .control(|field| choices().field(field).default_value(Some("b".into()))),
    )
    .unwrap();
    assert!(
        snapshot.html.contains("<input")
            && snapshot.html.contains("role=\"combobox\"")
            && snapshot.html.contains("aria-autocomplete=\"list\"")
            && snapshot.html.contains("value=\"Bravo\"")
    );
    assert!(
        snapshot.html.contains("name=\"plan\"") && snapshot.html.contains("value=\"b\" selected")
    );
    assert_eq!(snapshot.html.matches(" required=\"\"").count(), 1);
}
#[test]
fn bounded_receivers_and_huge_constant_or_live_search_reject_without_source_clones() {
    let app = App::memory();
    let consumed = Rc::new(std::cell::Cell::new(0));
    let count = consumed.clone();
    let widget = combobox("bound").options((0..1_000_000).map(move |index| {
        count.set(count.get() + 1);
        crate::select_option(format!("k{index}"), "Label")
    }));
    assert_eq!(consumed.get(), 1025);
    assert!(app.mount(widget).is_err());
    assert_eq!(app.stats().nodes, 0);
    assert!(app.mount(choices().search("x".repeat(1_000_000))).is_err());
    assert_eq!(app.stats().nodes, 0);
    let search = app.scope().cage("Alpha".to_owned());
    app.mount(choices().search(search)).unwrap();
    search.revise(|value| *value = "x".repeat(1_000_000));
    assert!(app.flush().is_err());
    assert_eq!(input(&app).value, "Alpha");
    search.revise(|value| *value = "Br".into());
    app.flush().unwrap();
    assert_eq!(input(&app).value, "Br");
}
#[test]
fn filters_are_finite_case_insensitive_and_support_prefix_or_no_filter() {
    assert!(ComboboxFilter::Contains.matches(&super::FilterLabel::new("Canadá"), "adá"));
    assert!(!ComboboxFilter::Prefix.matches(&super::FilterLabel::new("Canadá"), "adá"));
    assert!(ComboboxFilter::Prefix.matches(&super::FilterLabel::new("Canadá"), "can"));
    assert!(ComboboxFilter::None.matches(&super::FilterLabel::new("Canada"), "anything"));
}
#[test]
fn callback_captures_drop_outside_graph_borrows_when_widget_owner_retires() {
    struct Capture {
        source: Cage<usize>,
        released: Rc<std::cell::Cell<bool>>,
    }
    impl Drop for Capture {
        fn drop(&mut self) {
            self.released.set(self.source.try_get().is_ok());
        }
    }
    let app = App::memory();
    let released = Rc::new(std::cell::Cell::new(false));
    let capture = Capture {
        source: app.scope().cage(1),
        released: released.clone(),
    };
    let mounted = choices()
        .on_search_change(move |_| {
            let _ = &capture;
        })
        .mount(app.scope())
        .unwrap();
    drop(mounted);
    app.flush().unwrap();
    assert!(released.get());
    assert_eq!(app.stats().nodes, 0);
}
#[test]
fn filtering_before_binding_flush_rejects_queued_pointer_activation_and_stale_keyboard_commit() {
    use glory::render::Input;
    let (app, queue) = queued();
    let proposals = Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = proposals.clone();
    app.mount(
        choices()
            .default_value(Some("a".into()))
            .default_open(true)
            .on_value_change(move |value| out.borrow_mut().push(value)),
    )
    .unwrap();
    let editor = editor(&app);
    let alpha = option(&app, "Alpha");
    let revision = input(&app).revision;
    queue.borrow_mut().extend([
        Input::Event {
            node: editor,
            event: Event::ValueChanged {
                value: "Br".into(),
                composing: false,
                revision,
            },
        },
        Input::Event {
            node: alpha,
            event: Event::Activate,
        },
        Input::Event {
            node: editor,
            event: Event::Choice {
                from: editor,
                command: ChoiceCommand::Commit,
            },
        },
    ]);
    app.pump().unwrap();
    assert_eq!(*proposals.borrow(), [None]);
    assert_eq!(input(&app).value, "Br");
    assert!(!selected(&app, "Alpha"));
    assert!(!app.tree().active(alpha));
    assert!(!app.dispatch(alpha, Event::Activate).unwrap());
    app.dispatch(
        editor,
        Event::Choice {
            from: editor,
            command: ChoiceCommand::Commit,
        },
    )
    .unwrap();
    assert!(selected(&app, "Bravo"));
}
#[test]
fn all_same_revision_edits_in_a_host_tick_run_before_controlled_reconciliation() {
    use glory::render::Input;
    let (app, queue) = queued();
    let search = app.scope().cage(String::new());
    let observed = Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = observed.clone();
    app.mount(choices().search(search).on_search_change(move |value| {
        out.borrow_mut().push(value.clone());
        search.revise(|old| *old = value);
    }))
    .unwrap();
    let editor = editor(&app);
    let revision = input(&app).revision;
    queue
        .borrow_mut()
        .extend(["B", "Br"].map(|value| Input::Event {
            node: editor,
            event: Event::ValueChanged {
                value: value.into(),
                composing: false,
                revision,
            },
        }));
    app.pump().unwrap();
    assert_eq!(*observed.borrow(), ["B", "Br"]);
    assert_eq!(search.get(), "Br");
    assert_eq!(input(&app).value, "Br");
}
#[test]
fn closed_native_commit_stays_closed_and_is_distinct_from_option_selection() {
    let app = App::memory();
    let commits = Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = commits.clone();
    app.mount(
        choices()
            .default_value(Some("a".into()))
            .on_search_commit(move |value| out.borrow_mut().push(value)),
    )
    .unwrap();
    let editor = editor(&app);
    app.dispatch(
        editor,
        Event::Commit {
            value: "Alpha".into(),
            revision: input(&app).revision,
        },
    )
    .unwrap();
    assert_eq!(*commits.borrow(), ["Alpha"]);
    assert!(selected(&app, "Alpha"));
    assert_eq!(
        app.tree()
            .node(editor)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .expanded,
        Some(false)
    );
    edit(&app, "Alpha", false);
    assert_eq!(
        app.tree()
            .node(editor)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .expanded,
        Some(false)
    );
}
#[test]
fn readonly_during_composition_preserves_program_source_until_terminal_cleanup_without_value_proposals()
 {
    let app = App::memory();
    let search = app.scope().cage("Alpha".to_owned());
    let readonly = app.scope().cage(false);
    let proposed = Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = proposed.clone();
    app.mount(
        choices()
            .search(search)
            .readonly(readonly)
            .default_open(true)
            .default_value(Some("a".into()))
            .on_value_change(move |value| out.borrow_mut().push(value)),
    )
    .unwrap();
    let editor = editor(&app);
    let before = input(&app);
    app.dispatch(editor, Event::Composition { active: true })
        .unwrap();
    edit(&app, "preedit", true);
    readonly.revise(|value| *value = true);
    search.revise(|value| *value = "Program".into());
    app.flush().unwrap();
    assert_eq!(input(&app).value, before.value);
    app.dispatch(editor, Event::Composition { active: false })
        .unwrap();
    assert_eq!(input(&app).value, "Program");
    assert!(selected(&app, "Alpha"));
    assert!(proposed.borrow().is_empty());
}
#[test]
fn refusing_a_chosen_key_does_not_emit_an_extra_clear_when_local_search_accepts_its_label() {
    let app = App::memory();
    let source = app.scope().cage(Some("a".to_owned()));
    let proposed = Rc::new(std::cell::RefCell::new(Vec::new()));
    let output = proposed.clone();
    app.mount(
        choices()
            .value(source)
            .default_open(true)
            .on_value_change(move |value| output.borrow_mut().push(value)),
    )
    .unwrap();
    app.dispatch(option(&app, "Bravo"), Event::Activate)
        .unwrap();
    assert_eq!(*proposed.borrow(), [Some("b".into())]);
    assert_eq!(source.get(), Some("a".into()));
    assert!(selected(&app, "Alpha"));
    assert_eq!(input(&app).value, "Bravo");
    edit(&app, "User edit", false);
    assert_eq!(
        proposed.borrow().last(),
        Some(&None),
        "actual editing still proposes clearing a mismatched key"
    );
}
mod advanced;

#[test]
fn filtered_positions_use_fixed_declarations_and_skip_hidden_rows() {
    let declarations =
        std::collections::HashMap::from([("a".into(), 0), ("b".into(), 1), ("c".into(), 2)]);
    let matches = super::Matches { rows: vec![0, 2] };
    assert_eq!(matches.position(&declarations, "c"), Some(1));
    assert_eq!(matches.position(&declarations, "b"), None);
    assert_eq!(matches.position(&declarations, "missing"), None);
}
