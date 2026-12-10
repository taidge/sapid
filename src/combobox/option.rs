#[cfg(test)]
thread_local! {
    pub(super) static STYLE_RECOMPUTATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

use super::*;

pub(super) struct OptionPresentation<'a> {
    pub(super) check_position: Option<crate::SelectCheckPosition>,
    pub(super) aligned_labels: bool,
    pub(super) key: &'a str,
    pub(super) owner: &'a SemanticId,
    pub(super) common: &'a Common,
    pub(super) content: Option<&'a crate::SelectOptionContent>,
}

pub(super) fn mount_option(
    scope: &Scope,
    state: &Rc<State>,
    option: &glory::render::SelectOption,
    group_disabled: bool,
    presentation: OptionPresentation<'_>,
) -> Result {
    let OptionPresentation {
        check_position,
        aligned_labels,
        key,
        owner,
        common,
        content,
    } = presentation;
    let configured_check = check_position.is_some();
    let check_position = check_position.unwrap_or(crate::SelectCheckPosition::Hidden);
    let parent = scope;
    let item_scope = parent.child()?;
    let scope = &item_scope;
    let id = composite::id("combobox", key, "option", option.key.as_str())?;
    let reference = scope.cage(None);
    let visible_state = state.clone();
    let match_key = option.key.as_str().to_owned();
    let matching = scope.bond(move || visible_state.option_visible(&match_key));
    let allowed = !option.disabled && !group_disabled;
    let admitted_state = state.clone();
    let admit_key = option.key.as_str().to_owned();
    let enabled =
        scope.bond(move || allowed && matching.get() && admitted_state.option_admitted(&admit_key));
    let member = state.collection.register(
        scope,
        option.key.as_str(),
        reference,
        enabled,
        option.label.clone(),
    )?;
    let is_visible = glory::core::untracked(|| state.visible.try_get()).unwrap_or(false);
    let initial_active = if !is_visible {
        false
    } else if let Some(window) = state.window {
        glory::core::untracked(|| {
            window
                .active
                .try_with(|active| active.as_deref() == Some(option.key.as_str()))
        })
        .unwrap_or(false)
    } else {
        glory::core::untracked(|| state.cursor.current().ok().flatten().as_ref() == Some(&member))
    };
    let is_active = state
        .active_slots
        .register(scope, &member, initial_active)?;
    if let Some(members) = &state.window_members {
        let key = option.key.as_str().to_owned();
        members.borrow_mut().insert(key.clone(), member.clone());
        let weak = Rc::downgrade(members);
        let retired = member.clone();
        scope.on_cleanup(move || {
            if let Some(members) = weak.upgrade() {
                let mut map = members.borrow_mut();
                if map.get(&key) == Some(&retired) {
                    map.remove(&key);
                }
            }
        })?;
    }
    let selected = state.selected;
    let multiple = state
        .multiple
        .as_ref()
        .map(|multiple| multiple.selected_set);
    let option_key = option.key.as_str().to_owned();
    let semantic_owner = owner.clone();
    let checked = scope.bond(move || {
        multiple
            .map(|values| values.with(|v| v.contains(&option_key)))
            .unwrap_or_else(|| selected.get().as_deref() == Some(&option_key))
    });
    let metadata = scope.bond(move || {
        Some(Box::new(Semantics {
            id: Some(id.clone()),
            option: Some(OptionSemantics {
                owner: semantic_owner.clone(),
            }),
            selected: Some(checked.get()),
            hidden: !matching.get(),
            ..Default::default()
        }))
    });
    let mut base = if common.unstyled {
        Style::new()
    } else {
        common.theme.control(common.size)
    };
    if !common.unstyled {
        base.apply_patch(StylePatch::BorderWidth(Some(Edges::all(0.0))));
        base.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
    }
    if content.is_some() || check_position != crate::SelectCheckPosition::Hidden {
        base.apply_patch(StylePatch::Display(Some(Display::Flex)));
        base.apply_patch(StylePatch::Align(Some(Align::Center)));
        base.apply_patch(StylePatch::Gap(Some(8.)));
    }
    let styled = state.clone();
    let accent = common.theme.accent_soft;
    let foreground = common.theme.accent_text;
    let plain = common.unstyled;
    let styled_key = option.key.as_str().to_owned();
    let style: Vary<Style> = if plain && styled.window.is_none() {
        base.into()
    } else {
        scope
            .bond(move || {
                #[cfg(test)]
                STYLE_RECOMPUTATIONS.with(|count| count.set(count.get() + 1));
                let mut value = base.clone();
                if let Some(window) = styled.window {
                    let index = styled
                        .matches
                        .with(|m| m.positions.get(&styled_key).copied().unwrap_or_default());
                    value = value
                        .position(glory::style::Position::Absolute)
                        .left(Length::Px(0.))
                        .right(Length::Px(0.))
                        .top(Length::Px(index as f64 * window.row_height))
                        .height(Length::Px(window.row_height))
                        .overflow_y(Overflow::Hidden);
                }
                if !plain && is_active.get() {
                    value.apply_patch(StylePatch::Background(Some(accent)));
                    value.apply_patch(StylePatch::Color(Some(foreground)));
                }
                value
            })
            .into()
    };
    let controller = state.clone();
    let weak = scope.downgrade();
    let choose_key = option.key.as_str().to_owned();
    let pointer = state.clone();
    let pointer_weak = scope.downgrade();
    let pointer_member = member.clone();
    let pointer_key = choose_key.clone();
    let mut button = glory::ui::button()
        .label(option.label.clone())
        .focus(FocusMode::Programmatic)
        .class(format!(
            "sapid-combobox-option {}{}{}",
            common.theme.class(),
            if common.unstyled {
                " sapid-unstyled"
            } else {
                ""
            },
            if configured_check {
                " sapid-option-check-configured"
            } else {
                ""
            }
        ))
        .style(style)
        .semantics(metadata)
        .node_ref(reference)
        .enabled(enabled)
        .on(EventKind::Activate, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Err(error) = controller.choose(&choose_key) {
                scope.report_error(error);
                return;
            }
            controller.activated.emit(scope.id(), event);
        })
        .on(EventKind::PointerWithin, move |event| {
            let Some(scope) = pointer_weak.upgrade() else {
                return;
            };
            if matches!(
                event,
                Event::PointerWithin {
                    phase: glory::render::PointerPhase::Move,
                    ..
                }
            ) {
                let result = (|| -> Result {
                    if !pointer.composing.try_get()? {
                        if let Some(window) = pointer.window {
                            if enabled.get() && window.active.get().as_ref() != Some(&pointer_key) {
                                window
                                    .active
                                    .revise(|active| *active = Some(pointer_key.clone()));
                            }
                        } else {
                            pointer.cursor.observe(&pointer_member)?;
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                }
            }
        });
    if content.is_some() || check_position != crate::SelectCheckPosition::Hidden {
        let mut row: Vec<Box<dyn Widget>> = Vec::with_capacity(5);
        if check_position == crate::SelectCheckPosition::Left {
            row.push(Box::new(crate::select::option_check(
                scope,
                checked,
                aligned_labels,
            )));
        }
        if let Some(value) = content.and_then(|c| c.leading.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-combobox-option-leading")
                    .content(value.clone()),
            ));
        }
        row.push(Box::new(
            glory::ui::text()
                .class("sapid-combobox-option-label")
                .content(option.label.clone()),
        ));
        if let Some(value) = content.and_then(|c| c.description.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-combobox-option-description")
                    .content(value.clone())
                    .style(Style::new().color(common.theme.muted)),
            ));
        }
        if let Some(value) = content.and_then(|c| c.trailing.as_ref()) {
            row.push(Box::new(
                glory::ui::text()
                    .class("sapid-combobox-option-trailing")
                    .content(value.clone()),
            ));
        }
        if check_position == crate::SelectCheckPosition::Right {
            row.push(Box::new(crate::select::option_check(
                scope,
                checked,
                aligned_labels,
            )));
        }
        button = button
            .label("")
            .name(option.label.clone())
            .fill(glory::ui::group().fill(row));
    }
    button.show_in(scope)?;
    parent.retain(item_scope)?;
    Ok(())
}
