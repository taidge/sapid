use super::*;

pub(super) struct OptionPresentation<'a> {
    pub(super) key: &'a str,
    pub(super) owner: &'a SemanticId,
    pub(super) common: &'a Common,
    pub(super) option_class: &'a str,
    pub(super) base_style: &'a Style,
    pub(super) content: Option<&'a SelectOptionContent>,
    pub(super) check_position: SelectCheckPosition,
    pub(super) aligned_labels: bool,
    pub(super) initial_selected: Option<&'a str>,
    pub(super) initial_active: Option<&'a crate::collection::CollectionMember>,
}

pub(super) fn mount_option(
    scope: &Scope,
    state: &Rc<State>,
    option: &glory::render::SelectOption,
    group_disabled: bool,
    presentation: OptionPresentation<'_>,
    selected_slots: &mut HashMap<String, Cage<bool>>,
    active_slots: &mut Vec<(crate::collection::CollectionMember, Cage<bool>)>,
) -> Result {
    let OptionPresentation {
        key,
        owner,
        common,
        option_class,
        base_style,
        content,
        check_position,
        aligned_labels,
        initial_selected,
        initial_active,
    } = presentation;
    let parent = scope;
    let item_scope = parent.child()?;
    let scope = &item_scope;
    let id = composite::id("select", key, "option", option.key.as_str())?;
    let reference = scope.cage(None);
    let enabled = !option.disabled && !group_disabled;
    let member = state.collection.register(
        scope,
        option.key.as_str(),
        reference,
        enabled,
        option.label.clone(),
    )?;
    let option_key = option.key.as_str();
    let is_selected = scope.cage(initial_selected == Some(option_key));
    selected_slots.insert(option_key.to_owned(), is_selected);
    let is_active = scope.cage(initial_active == Some(&member));
    active_slots.push((member.clone(), is_active));
    let semantic_owner = owner.clone();
    let metadata = scope.bond(move || {
        Some(Box::new(Semantics {
            id: Some(id.clone()),
            option: Some(OptionSemantics {
                owner: semantic_owner.clone(),
            }),
            selected: Some(is_selected.get()),
            ..Default::default()
        }))
    });
    let controller = state.clone();
    let weak = scope.downgrade();
    let choose_key = option_key.to_owned();
    let pointer = state.clone();
    let weak_pointer = scope.downgrade();
    let pointer_member = member;
    let style: Vary<Style> = if common.unstyled {
        Style::new().into()
    } else {
        let base = base_style.clone();
        let accent = common.theme.accent_soft;
        let foreground = common.theme.accent_text;
        scope
            .bond(move || {
                let mut value = base.clone();
                if is_active.get() {
                    value.apply_patch(StylePatch::Background(Some(accent)));
                    value.apply_patch(StylePatch::Color(Some(foreground)));
                }
                value
            })
            .into()
    };
    let mut option_button = glory::ui::button()
        .label(option.label.clone())
        .focus(FocusMode::Programmatic)
        .class(option_class.to_owned())
        .style(style)
        .semantics(metadata)
        .node_ref(reference)
        .enabled(enabled)
        .on(EventKind::Activate, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Err(error) = controller.choose(Some(choose_key.clone())) {
                scope.report_error(error);
                return;
            }
            controller.activated.emit(scope.id(), event);
        })
        .on(EventKind::PointerWithin, move |event| {
            let Some(scope) = weak_pointer.upgrade() else {
                return;
            };
            if matches!(
                event,
                Event::PointerWithin {
                    phase: glory::render::PointerPhase::Move,
                    ..
                }
            ) && let Err(error) = pointer.cursor.observe(&pointer_member)
            {
                scope.report_error(error);
            }
        });
    if content.is_some() || check_position != SelectCheckPosition::Hidden {
        let checked = scope.bond(move || is_selected.get());
        option_button = crate::choice_option::option_row(
            scope,
            option_button,
            crate::choice_option::OptionRow {
                label: &option.label,
                content,
                check_position,
                aligned_labels,
                checked,
                check_class: "sapid-select-option-check",
                leading_class: "sapid-select-option-leading",
                label_class: "sapid-select-option-row sapid-select-option-label",
                description_class: "sapid-select-option-description",
                trailing_class: "sapid-select-option-trailing",
                description_color: None,
            },
        );
    }
    option_button.show_in(scope)?;
    parent.retain(item_scope)?;
    Ok(())
}
