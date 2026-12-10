use super::*;
use glory::render::NodeId;
use glory::render::Props;
use glory::ui::App;
fn nodes(app: &App) -> Vec<NodeId> {
    let tree = app.tree();
    let mut pending = tree.roots().to_vec();
    let mut result = Vec::new();
    while let Some(id) = pending.pop() {
        result.push(id);
        pending.extend(tree.node(id).unwrap().children.iter().copied());
    }
    result
}
fn trigger(app: &App) -> NodeId {
    nodes(app)
        .into_iter()
        .find(|id| {
            app.tree()
                .node(*id)
                .unwrap()
                .descriptor
                .view()
                .semantics
                .as_ref()
                .is_some_and(|s| s.combobox.is_some())
        })
        .unwrap()
}
fn option_node(app: &App, key: &str) -> NodeId {
    nodes(app)
        .into_iter()
        .find(|id| {
            let tree = app.tree();
            let d = tree.node(*id).unwrap().descriptor.view();
            d.semantics.as_ref().is_some_and(|s| s.option.is_some())
                && (matches!(d.props,Props::Button(button) if button.label==key)
                    || d.name.as_deref() == Some(key))
        })
        .unwrap()
}
#[test]
fn passive_option_descendants_update_activity_in_select_and_editable_choices() {
    for kind in 0..4 {
        let app = App::memory();
        let options = [
            crate::select_option("a", "Alpha"),
            crate::select_option("b", "Beta"),
        ];
        let content = SelectOptionContent::default().description("Second option");
        if kind == 0 {
            app.mount(
                select("passive-hover")
                    .default_open(true)
                    .options(options)
                    .option_content("b", content),
            )
            .unwrap();
        } else {
            let widget = crate::combobox("passive-hover")
                .default_open(true)
                .options(options)
                .option_content("b", content);
            app.mount(match kind {
                2 => widget.autocomplete(),
                3 => widget.multiple(),
                _ => widget,
            })
            .unwrap();
        }
        let trigger = trigger(&app);
        let beta = option_node(&app, "Beta");
        let child = nodes(&app)
            .into_iter()
            .find(|id| {
                matches!(app.tree().node(*id).unwrap().descriptor.view().props,
                    Props::Text(text) if text.content == "Second option")
            })
            .unwrap();
        app.dispatch(
            child,
            Event::Pointer {
                from: child,
                related: None,
                phase: glory::render::PointerPhase::Move,
            },
        )
        .unwrap();
        assert_eq!(
            app.tree().resolve_active_descendant(trigger).unwrap(),
            Some(beta),
            "kind {kind}: movement over a passive description belongs to its option"
        );
        app.clear().unwrap();
        assert_eq!(app.stats().nodes, 0);
    }
}

#[test]
fn custom_trigger_content_reads_accepted_state_once_and_retains_real_choice_semantics() {
    use std::cell::Cell;
    let app = App::memory();
    let selected = app.scope().cage(None::<String>);
    let accept = app.scope().cage(false);
    let caption = app.scope().cage(None);
    let calls = Rc::new(Cell::new(0));
    let mounted = calls.clone();
    app.mount(
        select("custom-target")
            .name("Framework")
            .placeholder("Choose framework")
            .value(selected)
            .on_value_change(move |value| {
                if accept.get() {
                    selected.revise(|old| *old = value)
                }
            })
            .options([
                crate::select_option("glory", "Glory"),
                crate::select_option("rust", "Rust"),
            ])
            .trigger_content(move |context| {
                mounted.set(mounted.get() + 1);
                glory::ui::group().fill(glory::ui::text().node_ref(caption).content(context.label))
            }),
    )
    .unwrap();
    let button = trigger(&app);
    let text = caption.get().unwrap();
    for accepted in [false, true] {
        accept.revise(|v| *v = accepted);
        app.flush().unwrap();
        for command in [ChoiceCommand::OpenLast, ChoiceCommand::Commit] {
            app.dispatch(
                button,
                Event::Choice {
                    from: button,
                    command,
                },
            )
            .unwrap();
        }
        let expected = if accepted { "Rust" } else { "Choose framework" };
        assert!(
            matches!(app.tree().node(text).unwrap().descriptor.view().props,Props::Text(p)if p.content==expected)
        );
    }
    selected.revise(|v| *v = Some("glory".into()));
    app.flush().unwrap();
    assert!(
        matches!(app.tree().node(text).unwrap().descriptor.view().props,Props::Text(p)if p.content=="Glory")
    );
    assert_eq!(calls.get(), 1);
    assert_eq!(trigger(&app), button);
    assert_eq!(
        app.tree()
            .node(button)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .combobox,
        Some(ComboboxKind::Select)
    );
    app.clear().unwrap();
    assert_eq!(app.stats().nodes, 0);
    assert_eq!(app.runtime_stats().tasks, 0);
}
#[test]
fn empty_listbox_has_a_bounded_passive_message_and_custom_trigger_rejects_nested_controls() {
    let app = App::memory();
    app.mount(
        select("empty-target")
            .default_open(true)
            .empty_message("No frameworks available"),
    )
    .unwrap();
    assert!(nodes(&app).into_iter().any(|id|matches!(app.tree().node(id).unwrap().descriptor.view().props,Props::Text(p)if p.content=="No frameworks available")));
    app.clear().unwrap();
    assert!(
        app.mount(
            select("nested-target")
                .name("Nested target")
                .trigger_content(|_| crate::button().label("Invalid nested action"))
        )
        .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
    assert!(
        app.mount(select("large-empty").empty_message("x".repeat(1025)))
            .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
}
#[test]
fn listbox_keeps_trigger_focus_contract_and_selection_distinct_from_activity() {
    let app = App::memory();
    app.mount(select("local").options([
        crate::select_option("a", "A"),
        crate::select_option("b", "B"),
        crate::select_option("c", "C").disabled(true),
    ]))
    .unwrap();
    let trigger = trigger(&app);
    app.dispatch(
        trigger,
        Event::Choice {
            from: trigger,
            command: ChoiceCommand::OpenLast,
        },
    )
    .unwrap();
    let tree = app.tree();
    let metadata = tree
        .node(trigger)
        .unwrap()
        .descriptor
        .view()
        .semantics
        .as_ref()
        .unwrap();
    assert_eq!(metadata.expanded, Some(true));
    assert!(
        metadata
            .active_descendant
            .as_ref()
            .unwrap()
            .as_str()
            .ends_with("1_b")
    );
    drop(tree);
    let b = option_node(&app, "B");
    assert_eq!(
        app.tree()
            .node(b)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(false)
    );
    app.dispatch(
        trigger,
        Event::Choice {
            from: trigger,
            command: ChoiceCommand::Commit,
        },
    )
    .unwrap();
    assert_eq!(
        app.tree()
            .node(b)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(true)
    );
    let tree = app.tree();
    let metadata = tree
        .node(trigger)
        .unwrap()
        .descriptor
        .view()
        .semantics
        .as_ref()
        .unwrap();
    assert_eq!(metadata.expanded, Some(false));
    assert_eq!(metadata.active_descendant, None);
}
#[test]
fn controlled_rejection_does_not_write_sources_or_leave_stale_active_relations() {
    let app = App::memory();
    let value = app.scope().cage(Some("a".to_owned()));
    let open = app.scope().cage(true);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let typed = calls.clone();
    app.mount(
        select("controlled")
            .value(value)
            .open(open)
            .options([
                crate::select_option("a", "A"),
                crate::select_option("b", "B"),
            ])
            .on_value_change(move |value| typed.borrow_mut().push(value)),
    )
    .unwrap();
    let trigger = trigger(&app);
    let b = option_node(&app, "B");
    app.dispatch(b, Event::Activate).unwrap();
    assert_eq!(value.get(), Some("a".into()));
    assert!(open.get());
    assert_eq!(*calls.borrow(), [Some("b".into())]);
    assert_eq!(
        app.tree()
            .node(b)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(false)
    );
    open.revise(|value| *value = false);
    app.flush().unwrap();
    assert_eq!(
        app.tree()
            .node(trigger)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .active_descendant,
        None
    );
}
#[test]
fn field_required_is_on_the_visible_trigger_and_proxy_only_carries_successful_values() {
    let snapshot = glory::ssr::snapshot(
        crate::field("field-choice")
            .label("Plan")
            .required(true)
            .form_name("plan")
            .control(|field| {
                select("plan")
                    .field(field)
                    .default_value(Some("a".into()))
                    .option(crate::select_option("a", "A").value("business"))
            }),
    )
    .unwrap();
    assert!(
        snapshot.html.contains("role=\"combobox\"")
            && snapshot.html.contains("aria-required=\"true\"")
            && snapshot.html.contains("role=\"listbox\"")
            && snapshot.html.contains("role=\"option\"")
    );
    assert!(
        !snapshot.html.contains(" required=\"\"")
            && snapshot.html.contains("name=\"plan\"")
            && snapshot.html.contains("value=\"business\" selected")
    );
}
#[test]
fn bounded_configuration_and_initial_controlled_sources_fail_before_nodes() {
    let app = App::memory();
    let seen = Rc::new(std::cell::Cell::new(0));
    let count = seen.clone();
    let widget = select("bounded").options((0..1_000_000).map(move |index| {
        count.set(count.get() + 1);
        crate::select_option(format!("k{index}"), "Label")
    }));
    assert_eq!(seen.get(), 1025);
    assert!(app.mount(widget).is_err());
    assert_eq!(app.stats().nodes, 0);
    assert!(
        app.mount(select("large").value(Some("x".repeat(1_000_000))))
            .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
}

#[test]
fn readonly_after_open_still_allows_escape_without_value_interaction() {
    let app = App::memory();
    let readonly = app.scope().cage(false);
    app.mount(
        select("readonly-open")
            .readonly(readonly)
            .default_open(true)
            .default_value(Some("a".into()))
            .options([
                crate::select_option("a", "A"),
                crate::select_option("b", "B"),
            ]),
    )
    .unwrap();
    readonly.revise(|value| *value = true);
    app.flush().unwrap();
    let trigger = trigger(&app);
    app.dispatch(option_node(&app, "B"), Event::Activate)
        .unwrap();
    assert_eq!(
        app.tree()
            .node(option_node(&app, "A"))
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(true)
    );
    app.dispatch(
        trigger,
        Event::Choice {
            from: trigger,
            command: ChoiceCommand::Close,
        },
    )
    .unwrap();
    let tree = app.tree();
    let semantics = tree
        .node(trigger)
        .unwrap()
        .descriptor
        .view()
        .semantics
        .as_ref()
        .unwrap();
    assert_eq!(semantics.expanded, Some(false));
    assert_eq!(semantics.active_descendant, None);
}

#[test]
fn unstyled_retains_layout_without_panel_or_clear_button_appearance() {
    let app = App::memory();
    app.mount(
        select("unstyled")
            .unstyled()
            .clearable(true)
            .default_value(Some("a".into()))
            .option(crate::select_option("a", "A")),
    )
    .unwrap();
    let tree = app.tree();
    for id in nodes(&app) {
        let descriptor = tree.node(id).unwrap().descriptor.view();
        if descriptor.role == Some(Role::Listbox)
            || descriptor.name.as_deref() == Some("Clear selection")
            || descriptor
                .classes
                .iter()
                .any(|class| class == "sapid-select")
            || matches!(descriptor.props, Props::Button(button) if button.label == "A")
        {
            assert_eq!(descriptor.style.get_background(), None);
            assert_eq!(descriptor.style.get_border_width(), None);
            assert_eq!(descriptor.style.get_border_color(), None);
        }
    }
}

#[test]
fn invalid_live_source_preserves_last_valid_selection_and_recovers() {
    let app = App::memory();
    let value = app.scope().cage(Some("a".to_owned()));
    app.mount(select("recover").value(value).options([
        crate::select_option("a", "A"),
        crate::select_option("b", "B"),
    ]))
    .unwrap();
    value.revise(|value| *value = Some("x".repeat(1_000_000)));
    assert!(app.flush().is_err());
    let a = option_node(&app, "A");
    assert_eq!(
        app.tree()
            .node(a)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(true)
    );
    value.revise(|value| *value = Some("b".into()));
    app.flush().unwrap();
    let b = option_node(&app, "B");
    assert_eq!(
        app.tree()
            .node(b)
            .unwrap()
            .descriptor
            .view()
            .semantics
            .as_ref()
            .unwrap()
            .selected,
        Some(true)
    );
}

#[test]
fn repeated_typeahead_cycles_activity_without_reselecting_the_controlled_value() {
    let app = App::memory();
    let selected = app.scope().cage(Some("a".to_owned()));
    let open = app.scope().cage(true);
    let readonly = app.scope().cage(false);
    let enabled = app.scope().cage(true);
    app.mount(
        select("typeahead-cycle")
            .value(selected)
            .open(open)
            .readonly(readonly)
            .enabled(enabled)
            .options([
                crate::select_option("a", "Alpha"),
                crate::select_option("b", "Beta"),
                crate::select_option("c", "Bravo"),
            ]),
    )
    .unwrap();
    let trigger = trigger(&app);
    let search = |at_millis| Event::Typeahead {
        from: trigger,
        text: "b".into(),
        at_millis,
    };
    app.dispatch(trigger, search(100)).unwrap();
    assert_eq!(
        app.tree().resolve_active_descendant(trigger).unwrap(),
        Some(option_node(&app, "Beta"))
    );
    app.dispatch(trigger, search(101)).unwrap();
    assert_eq!(
        app.tree().resolve_active_descendant(trigger).unwrap(),
        Some(option_node(&app, "Bravo"))
    );
    assert_eq!(selected.get(), Some("a".into()));
    readonly.revise(|value| *value = true);
    app.flush().unwrap();
    app.dispatch(trigger, search(102)).unwrap();
    assert_eq!(
        app.tree().resolve_active_descendant(trigger).unwrap(),
        Some(option_node(&app, "Bravo"))
    );
    enabled.revise(|value| *value = false);
    app.flush().unwrap();
    app.dispatch(trigger, search(103)).unwrap();
    assert_eq!(app.tree().resolve_active_descendant(trigger).unwrap(), None);
    assert_eq!(selected.get(), Some("a".into()));
    enabled.revise(|value| *value = true);
    readonly.revise(|value| *value = false);
    open.revise(|value| *value = false);
    app.flush().unwrap();
    app.dispatch(trigger, search(104)).unwrap();
    assert_eq!(app.tree().resolve_active_descendant(trigger).unwrap(), None);
    assert!(!open.get());
    assert_eq!(selected.get(), Some("a".into()));
}

#[test]
fn native_keys_in_one_drained_tick_use_live_open_state_instead_of_old_dom_metadata() {
    use glory::render::{
        Capabilities, Error, Input, KeyboardInput, Mutation, Query, QueryToken, Receipt, Render,
        RuntimeId, memory::Memory,
    };
    struct Queued {
        memory: Memory,
        input: Rc<RefCell<Vec<Input>>>,
    }
    impl Render for Queued {
        fn style_profile(&self) -> glory::style::Profile {
            glory::style::Profile::RECORD
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
        fn apply(
            &mut self,
            mutations: &[Mutation],
        ) -> std::result::Result<Receipt, glory::render::ApplyError> {
            self.memory.apply(mutations)
        }
        fn request(&mut self, query: Query, token: QueryToken) -> std::result::Result<(), Error> {
            self.memory.request(query, token)
        }
        fn drain(&mut self, inputs: &mut Vec<Input>) {
            inputs.append(&mut self.input.borrow_mut());
            self.memory.drain(inputs);
        }
    }
    let input = Rc::new(RefCell::new(Vec::new()));
    let queue = input.clone();
    let app = App::new(move |runtime: RuntimeId| Queued {
        memory: Memory::new(runtime),
        input: queue,
    });
    let selected = app.scope().cage(Some("a".to_owned()));
    let proposals = Rc::new(RefCell::new(Vec::new()));
    let out = proposals.clone();
    app.mount(
        select("rapid")
            .value(selected)
            .on_value_change(move |value| {
                out.borrow_mut().push(value.clone());
                selected.revise(|current| *current = value);
            })
            .options([
                crate::select_option("a", "Alpha"),
                crate::select_option("b", "Beta"),
            ]),
    )
    .unwrap();
    let trigger = trigger(&app);
    for key in ["ArrowDown", "ArrowDown", "Enter"] {
        let command = KeyboardInput {
            key,
            ..Default::default()
        }
        .choice(ComboboxKind::Select, false)
        .unwrap();
        input.borrow_mut().push(Input::Event {
            node: trigger,
            event: Event::Choice {
                from: trigger,
                command,
            },
        });
    }
    app.pump().unwrap();
    assert_eq!(selected.get(), Some("b".into()));
    assert_eq!(*proposals.borrow(), [Some("b".into())]);
    assert_eq!(app.tree().resolve_active_descendant(trigger).unwrap(), None);
    app.dispatch(
        trigger,
        Event::Choice {
            from: trigger,
            command: ChoiceCommand::Next,
        },
    )
    .unwrap();
    input.borrow_mut().extend([
        Input::Event {
            node: trigger,
            event: Event::Choice {
                from: trigger,
                command: ChoiceCommand::Close,
            },
        },
        Input::Event {
            node: option_node(&app, "Alpha"),
            event: Event::Activate,
        },
    ]);
    app.pump().unwrap();
    assert_eq!(selected.get(), Some("b".into()));
    assert_eq!(*proposals.borrow(), [Some("b".into())]);
}

#[test]
fn finite_option_content_loading_check_position_and_dropdown_geometry_are_real() {
    let app = App::memory();
    app.mount(
        select("presented")
            .default_open(true)
            .default_value(Some("a".into()))
            .loading(true)
            .check_position(SelectCheckPosition::Right)
            .max_dropdown_height(180.0)
            .popup_placement(glory::render::AnchorPlacement::new(
                glory::render::AnchorSide::Top,
                glory::render::AnchorAlign::End,
            ))
            .options([
                crate::select_option("a", "Alpha"),
                crate::select_option("b", "Beta"),
            ])
            .option_content(
                "a",
                SelectOptionContent::default()
                    .leading("A")
                    .description("First option")
                    .trailing("⌘1"),
            ),
    )
    .unwrap();
    let class_count = |class: &str| {
        nodes(&app)
            .into_iter()
            .filter(|id| {
                app.tree()
                    .node(*id)
                    .unwrap()
                    .descriptor
                    .view()
                    .classes
                    .iter()
                    .any(|value| value == class)
            })
            .count()
    };
    assert_eq!(class_count("sapid-select-loading"), 1);
    assert_eq!(class_count("sapid-select-option-leading"), 1);
    assert_eq!(class_count("sapid-select-option-description"), 1);
    assert_eq!(class_count("sapid-select-option-trailing"), 1);
    assert_eq!(class_count("sapid-select-option-check"), 2);
    let panel = nodes(&app)
        .into_iter()
        .find(|id| app.tree().node(*id).unwrap().descriptor.view().role == Some(Role::Listbox))
        .unwrap();
    let tree = app.tree();
    let view = tree.node(panel).unwrap().descriptor.view();
    assert_eq!(view.style.get_max_height(), Some(Limit::Px(180.0)));
    let LayerPlacement::Anchor(placement) = &view
        .semantics
        .as_ref()
        .unwrap()
        .layer
        .as_ref()
        .unwrap()
        .placement
    else {
        panic!("anchor placement")
    };
    assert_eq!(placement.side, glory::render::AnchorSide::Top);
    assert_eq!(placement.align, glory::render::AnchorAlign::End);
}

#[test]
fn option_content_and_dropdown_height_reject_invalid_configuration_before_nodes() {
    let app = App::memory();
    assert!(
        app.mount(
            select("unknown-content")
                .option(crate::select_option("a", "Alpha"))
                .option_content("missing", SelectOptionContent::default().description("No")),
        )
        .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
    assert!(
        app.mount(
            select("bad-height")
                .option(crate::select_option("a", "Alpha"))
                .max_dropdown_height(20.0),
        )
        .is_err()
    );
    assert_eq!(app.stats().nodes, 0);
}
