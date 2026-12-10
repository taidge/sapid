use super::*;

pub(crate) fn option_check(
    scope: &Scope,
    checked: glory::Bond<bool>,
    aligned: bool,
) -> glory::ui::Text {
    glory::ui::text()
        .class("sapid-select-option-check")
        .content(scope.bond(move || {
            if checked.get() {
                "✓".to_owned()
            } else {
                String::new()
            }
        }))
        .style(scope.bond(move || {
            Style::new()
                .display(if checked.get() || aligned {
                    glory::style::Display::Block
                } else {
                    glory::style::Display::None
                })
                .width(Length::Px(16.))
        }))
}

pub(super) struct OptionPresentation<'a> {
    pub(super) key: &'a str,
    pub(super) owner: &'a SemanticId,
    pub(super) common: &'a Common,
    pub(super) content: Option<&'a SelectOptionContent>,
    pub(super) check_position: SelectCheckPosition,
    pub(super) aligned_labels: bool,
}

pub(super) fn mount_option(
    scope: &Scope,
    state: &Rc<State>,
    option: &glory::render::SelectOption,
    group_disabled: bool,
    presentation: OptionPresentation<'_>,
) -> Result {
    let OptionPresentation {
        key,
        owner,
        common,
        content,
        check_position,
        aligned_labels,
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
    let selected = state.selected;
    let option_key = option.key.as_str().to_owned();
    let check_key = option_key.clone();
    let semantic_owner = owner.clone();
    let metadata = scope.bond(move || {
        Some(Box::new(Semantics {
            id: Some(id.clone()),
            option: Some(OptionSemantics {
                owner: semantic_owner.clone(),
            }),
            selected: Some(selected.get().as_deref() == Some(&option_key)),
            ..Default::default()
        }))
    });
    let controller = state.clone();
    let weak = scope.downgrade();
    let choose_key = option.key.as_str().to_owned();
    let pointer = state.clone();
    let weak_pointer = scope.downgrade();
    let pointer_member = member.clone();
    let mut base = if common.unstyled {
        Style::new()
    } else {
        common.theme.control(common.size)
    };
    if !common.unstyled {
        base.apply_patch(StylePatch::BorderWidth(Some(Edges::all(0.0))));
        base.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
    }
    let styled = state.clone();
    let styled_member = member.clone();
    let accent = common.theme.accent_soft;
    let foreground = common.theme.accent_text;
    let plain = common.unstyled;
    let style = scope.bond(move || {
        let mut value = base.clone();
        if !plain && styled.cursor.current().ok().flatten().as_ref() == Some(&styled_member) {
            value.apply_patch(StylePatch::Background(Some(accent)));
            value.apply_patch(StylePatch::Color(Some(foreground)));
        }
        value
    });
    let mut option_button = glory::ui::button()
        .label(option.label.clone())
        .focus(FocusMode::Programmatic)
        .class(format!("sapid-select-option {}", common.theme.class()))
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
        let checked = scope.bond(move || selected.get().as_deref() == Some(check_key.as_str()));
        let check = || option_check(scope, checked, aligned_labels);
        let mut row: Vec<Box<dyn Widget>> = Vec::with_capacity(4);
        if check_position == SelectCheckPosition::Left {
            row.push(Box::new(check()));
        }
        if let Some(value) = content.and_then(|value| value.leading.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-select-option-leading")
                    .content(value.clone()),
            ));
        }
        row.push(Box::new(
            glory::ui::text()
                .class("sapid-select-option-row sapid-select-option-label")
                .content(option.label.clone()),
        ));
        if let Some(value) = content.and_then(|value| value.description.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-select-option-description")
                    .content(value.clone()),
            ));
        }
        if let Some(value) = content.and_then(|value| value.trailing.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-select-option-trailing")
                    .content(value.clone()),
            ));
        }
        if check_position == SelectCheckPosition::Right {
            row.push(Box::new(check()));
        }
        option_button = option_button
            .label("")
            .name(option.label.clone())
            .fill(glory::ui::group().fill(row));
    }
    option_button.show_in(scope)?;
    parent.retain(item_scope)?;
    Ok(())
}
