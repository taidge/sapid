use super::*;

pub(super) fn menu_item_style(common: &Common) -> glory::style::Style {
    let mut style = common
        .theme
        .control(common.size)
        .border_width(Edges::all(0.0))
        .min_height(Length::Px(32.0))
        .padding(Edges {
            top: 5.0,
            bottom: 5.0,
            left: 9.0,
            right: 9.0,
        })
        .display(glory::style::Display::InlineFlex)
        .width(Length::Percent(100.))
        .gap(8.);
    style.apply_patch(StylePatch::Align(Some(glory::style::Align::Center)));
    style.apply_patch(StylePatch::Justify(Some(glory::style::Justify::Start)));
    style
}
pub(super) fn menu_style(common: &Common) -> glory::style::Style {
    let mut style = composite::column(2.0)
        .width(Length::Px(220.0))
        .padding(Edges::all(5.0))
        .radius(common.theme.radius);
    style.apply_patch(StylePatch::Background(Some(common.theme.surface)));
    style.apply_patch(StylePatch::Color(Some(common.theme.foreground)));
    style.apply_patch(StylePatch::BorderWidth(Some(Edges::all(1.))));
    style.apply_patch(StylePatch::BorderStyle(Some(
        glory::style::BorderStyle::Solid,
    )));
    style.apply_patch(StylePatch::BorderColor(Some(common.theme.border)));
    style
}

/// Construct the intrinsic control in its own mounted Owner, then register it.
/// Both Button and Check expose the same typed member contract.
#[allow(clippy::too_many_arguments)]
pub(super) fn mount_member<W: MenuControl>(
    scope: &Scope,
    state: &Rc<MenuState>,
    control: W,
    parent: &Common,
    common: &mut Common,
    key: &str,
    label: Vary<String>,
    reference: Cage<Option<NodeId>>,
    own_enabled: Vary<bool>,
    mut semantics: Semantics,
    expanded: Option<Vary<bool>>,
    checked: Option<Vary<bool>>,
    activation: impl FnMut(Event) + 'static,
) -> Result<NodeId> {
    common.theme = parent.theme.clone();
    common.size = parent.size;
    common.unstyled |= parent.unstyled;
    let owner = scope.child()?;
    let token = owner.cage(None::<CollectionMember>);
    let roving = state.roving.clone();
    let searchable = state.search_editor.is_some();
    let focus = owner.bond(move || {
        if !searchable
            && token
                .get()
                .is_some_and(|member| roving.is_tab_stop(&member).unwrap_or(false))
        {
            FocusMode::TabStop
        } else {
            FocusMode::Programmatic
        }
    });
    let root = state.enabled.clone();
    let flag = own_enabled;
    let enabled: Vary<bool> = owner.bond(move || root.get() && flag.get()).into();
    semantics.navigation_item = true;
    let declaration = if searchable {
        Some((
            semantics
                .id
                .clone()
                .ok_or(invalid("menu search actions need stable names"))?,
            semantics
                .menu_item
                .as_ref()
                .ok_or(invalid("menu search actions need item metadata"))?
                .kind,
        ))
    } else {
        None
    };
    let can_navigate = enabled.clone();
    let metadata = owner.bond(move || {
        let mut metadata = semantics.clone();
        if metadata.link_open.is_some() {
            metadata.disabled = !can_navigate.get();
            metadata.link_request = metadata.disabled;
        }
        if let Some(expanded) = &expanded {
            metadata.expanded = Some(expanded.get());
        }
        composite::metadata(metadata)
    });
    let available = enabled.clone();
    let identity = owner.id();
    let mut activation = activation;
    let guarded = move |event| {
        if identity.is_alive() && available.get() {
            activation(event);
        }
    };
    let mut guarded = Some(guarded);
    let dispatch = searchable.then(|| search::handler(guarded.take().expect("one action handler")));
    let control = if let Some(dispatch) = &dispatch {
        let callback = dispatch.clone();
        control.member(
            focus.into(),
            enabled.clone(),
            metadata.into(),
            move |event| callback.borrow_mut()(event),
        )
    } else {
        control.member(
            focus.into(),
            enabled.clone(),
            metadata.into(),
            guarded.take().expect("one action handler"),
        )
    };
    let mounted = control.mount(&owner)?;
    let member = state
        .collection
        .register(mounted.scope(), key, reference, enabled, label)?;
    token.revise(|token| *token = Some(member.clone()));
    let node = reference.get().ok_or(glory::ui::Error::Gone)?;
    if let Some((name, kind)) = declaration {
        state.activations.borrow_mut().push(search::Activation {
            node,
            name,
            kind,
            checked,
            callback: Rc::downgrade(dispatch.as_ref().expect("search action handler")),
        });
        let weak = Rc::downgrade(state);
        owner.on_cleanup(move || {
            if let Some(state) = weak.upgrade() {
                state
                    .activations
                    .borrow_mut()
                    .retain(|item| item.node != node);
            }
        })?;
    }
    let mut pointer_observers = common
        .handlers
        .remove(&EventKind::Pointer)
        .unwrap_or_default();
    let instance = owner.id();
    owner.on(node, EventKind::Pointer, move |event| {
        observe(&mut pointer_observers, instance, event);
    })?;
    // Passive icons and labels have their own origins. Movement belongs to
    // this member; only crossing its actual boundary cancels a hover task.
    let live = state.clone();
    let weak = owner.downgrade();
    let mut boundary_observers = common
        .handlers
        .remove(&EventKind::PointerWithin)
        .unwrap_or_default();
    owner.on(node, EventKind::PointerWithin, move |event| {
        let Some(scope) = weak.upgrade() else { return };
        if let Event::PointerWithin { phase, .. } = &event
            && matches!(phase, PointerPhase::Move | PointerPhase::Leave)
            && let Err(error) = live.pointer(&scope, node, *phase)
        {
            scope.report_error(error);
            return;
        }
        observe(&mut boundary_observers, instance, event);
    })?;
    let roving = state.roving.clone();
    let weak = owner.downgrade();
    let mut focus_observers = common
        .handlers
        .remove(&EventKind::FocusChanged)
        .unwrap_or_default();
    owner.on(node, EventKind::FocusChanged, move |event| {
        let Some(scope) = weak.upgrade() else { return };
        if event == Event::FocusChanged(true)
            && let Err(error) = roving.observe(&member)
        {
            scope.report_error(error);
            return;
        }
        observe(&mut focus_observers, instance, event);
    })?;
    for (kind, mut observers) in std::mem::take(&mut common.handlers) {
        let live = state.clone();
        let weak = owner.downgrade();
        owner.on(node, kind, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            let result = match &event {
                Event::Navigate { from, command } => live.navigate(&scope, *from, *command),
                Event::Menu { from, command } => live.command(&scope, *from, *command),
                Event::Typeahead {
                    from,
                    text,
                    at_millis,
                } => live.typeahead(&scope, *from, text, *at_millis),
                _ => Ok(()),
            };
            if let Err(error) = result {
                scope.report_error(error);
                return;
            }
            observe(&mut observers, instance, event);
        })?;
    }
    owner.retain(mounted)?;
    scope.retain(owner)?;
    Ok(node)
}
pub(super) trait MenuControl: Widget + Sized {
    fn member(
        self,
        focus: Vary<FocusMode>,
        enabled: Vary<bool>,
        semantics: Vary<Option<Box<Semantics>>>,
        activation: impl FnMut(Event) + 'static,
    ) -> Self;
}
impl MenuControl for glory::ui::Button {
    fn member(
        self,
        focus: Vary<FocusMode>,
        enabled: Vary<bool>,
        semantics: Vary<Option<Box<Semantics>>>,
        activation: impl FnMut(Event) + 'static,
    ) -> Self {
        self.focus(focus)
            .enabled(enabled)
            .semantics(semantics)
            .on(EventKind::Activate, activation)
    }
}
impl MenuControl for glory::ui::Link {
    fn member(
        self,
        focus: Vary<FocusMode>,
        _enabled: Vary<bool>,
        semantics: Vary<Option<Box<Semantics>>>,
        activation: impl FnMut(Event) + 'static,
    ) -> Self {
        self.focus(focus)
            .semantics(semantics)
            .on(EventKind::Activate, activation)
    }
}
impl MenuControl for glory::ui::Check {
    fn member(
        self,
        focus: Vary<FocusMode>,
        enabled: Vary<bool>,
        semantics: Vary<Option<Box<Semantics>>>,
        activation: impl FnMut(Event) + 'static,
    ) -> Self {
        self.focus(focus)
            .enabled(enabled)
            .semantics(semantics)
            .on(EventKind::CheckedChanged, activation)
    }
}

pub(super) fn build_item(
    scope: &Scope,
    state: &Rc<MenuState>,
    parent: &Common,
    namespace: &str,
    path: &[String],
    menu_id: &SemanticId,
    mut item: MenuItem,
) -> Result {
    let owner = content::member_scope(scope, item.visible.clone())?;
    item.common.enabled =
        content::filter_enabled(&owner, item.common.enabled.clone(), item.visible);
    let reference = item.common.node_ref.unwrap_or_else(|| owner.cage(None));
    let enabled = item.common.enabled.clone();
    item.common.theme = parent.theme.clone();
    item.common.size = parent.size;
    item.common.unstyled |= parent.unstyled;
    search::highlight_style(&owner, state, &mut item.common, reference);
    let mut path = path.to_vec();
    path.push(item.key.clone());
    let semantics = Semantics {
        id: Some(id(namespace, &path, "item")?),
        menu_item: Some(MenuItemSemantics {
            kind: if item.kind == ItemKind::Action {
                MenuItemKind::Action
            } else {
                MenuItemKind::Checkbox
            },
            owner: menu_id.clone(),
        }),
        ..Default::default()
    };
    let callback = Callback::new(
        item.activated
            .take()
            .map(|mut callback| Box::new(move |()| callback()) as Box<dyn FnMut(())>),
    );
    let live = state.clone();
    let close = item.close;
    let instance = owner.id();
    let weak = owner.downgrade();
    if item.kind == ItemKind::Action {
        let mut observers = item
            .common
            .handlers
            .remove(&EventKind::Activate)
            .unwrap_or_default();
        let activate = move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if !live.visible.get() {
                return;
            }
            callback.emit(instance, ());
            if instance.is_alive()
                && close
                && let Err(error) = live.root_close()
            {
                scope.report_error(error);
                return;
            }
            observe(&mut observers, instance, event);
        };
        if let Some((href, open)) = item.href.take() {
            let mut semantics = semantics;
            semantics.link_open = Some(open);
            let native = glory::ui::link().target(href).node_ref(reference);
            let native = if item.sections.is_empty() {
                native.label(item.label.clone())
            } else {
                native
                    .name(item.label.clone())
                    .label("")
                    .fill(item.sections.children(item.label.clone()))
            };
            let native = configure!(
                item.common,
                native,
                &owner,
                "sapid-menu-item sapid-menu-link",
                menu_item_style(parent)
            );
            mount_member(
                &owner,
                state,
                native,
                parent,
                &mut item.common,
                &item.key,
                item.label,
                reference,
                enabled,
                semantics,
                None,
                None,
                activate,
            )?;
        } else {
            let native = item
                .sections
                .decorate(glory::ui::button().node_ref(reference), item.label.clone());
            let native = configure!(
                item.common,
                native,
                &owner,
                "sapid-menu-item",
                menu_item_style(parent)
            );
            mount_member(
                &owner,
                state,
                native,
                parent,
                &mut item.common,
                &item.key,
                item.label,
                reference,
                enabled,
                semantics,
                None,
                None,
                activate,
            )?;
        }
    } else {
        let control = item.checked.mount(&owner);
        let initial = control.source.try_get()?;
        let dirty = Dirty::new(&owner);
        let changed = Callback::new(item.changed.take());
        let accepted = control.clone();
        let pulse = dirty.clone();
        let native = configure!(
            item.common,
            glory::ui::check()
                .label(item.label.clone())
                .checked(initial)
                .node_ref(reference),
            &owner,
            "sapid-menu-item sapid-menu-check",
            menu_item_style(parent)
        );
        let mut observers = item
            .common
            .handlers
            .remove(&EventKind::CheckedChanged)
            .unwrap_or_default();
        let node = mount_member(
            &owner,
            state,
            native,
            parent,
            &mut item.common,
            &item.key,
            item.label,
            reference,
            enabled,
            semantics,
            None,
            Some(control.source.clone()),
            move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    if !live.visible.try_get()? {
                        return Ok(());
                    }
                    if let Event::CheckedChanged(value) = &event {
                        accepted.accept(value)?;
                        pulse.touch()?;
                        changed.emit(instance, *value);
                        if instance.is_alive() {
                            callback.emit(instance, ());
                        }
                        if instance.is_alive() && close {
                            live.root_close()?;
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                    return;
                }
                observe(&mut observers, instance, event);
            },
        )?;
        let weak = owner.downgrade();
        let mut previous = initial;
        owner.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let value = control.source.try_get()?;
                if dirty.take() || value != previous {
                    scope.patch(node, Patch::Checked(Change::Set(value)))?;
                    previous = value;
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
    }
    scope.retain(owner)?;
    Ok(())
}
pub(super) fn build_radios(
    scope: &Scope,
    state: &Rc<MenuState>,
    parent: &Common,
    namespace: &str,
    path: &[String],
    menu_id: &SemanticId,
    group: MenuRadioGroup,
) -> Result {
    let owner = scope.child()?;
    let mut group_path = path.to_vec();
    group_path.push(group.key);
    let group_id = id(namespace, &group_path, "group")?;
    let control = group.value.mount(&owner);
    let keys = Rc::new(
        group
            .items
            .iter()
            .map(|item| item.key.clone())
            .collect::<Vec<_>>(),
    );
    let known = keys.clone();
    let selected = composite::validated(&owner, &control.source, move |value| {
        if value.is_empty() || known.contains(value) {
            Ok(())
        } else {
            Err(invalid("unknown menu radio value"))
        }
    })?;
    let mut group_widget = glory::ui::view()
        .role(Role::Group)
        .class(if parent.unstyled {
            "sapid-menu-radio-group sapid-unstyled"
        } else {
            "sapid-menu-radio-group"
        })
        .semantics(composite::metadata(Semantics {
            id: Some(group_id.clone()),
            ..Default::default()
        }));
    let label = group.label;
    if !label.get().is_empty() {
        group_widget = group_widget.name(label);
    }
    let reference = owner.cage(None);
    group_widget.node_ref(reference).show_in(&owner)?;
    let content = owner.child_in(reference.get().ok_or(glory::ui::Error::Gone)?)?;
    let dirty = Dirty::new(&owner);
    let callback = Callback::new(group.changed);
    let initial = selected.get();
    let mut references = Vec::new();
    for mut item in group.items {
        let row = content::member_scope(&content, item.visible.clone())?;
        item.common.enabled =
            content::filter_enabled(&row, item.common.enabled.clone(), item.visible);
        item.common.theme = parent.theme.clone();
        item.common.size = parent.size;
        item.common.unstyled |= parent.unstyled;
        let reference = item.common.node_ref.unwrap_or_else(|| row.cage(None));
        search::highlight_style(&row, state, &mut item.common, reference);
        references.push(reference);
        let enabled = item.common.enabled.clone();
        let value = item.key.clone();
        let accepted = control.clone();
        let changed = callback.clone();
        let pulse = dirty.clone();
        let mut item_path = group_path.clone();
        item_path.push(item.key.clone());
        let semantics = Semantics {
            id: Some(id(namespace, &item_path, "item")?),
            menu_item: Some(MenuItemSemantics {
                kind: MenuItemKind::Radio,
                owner: menu_id.clone(),
            }),
            check_group: Some(group_id.clone()),
            ..Default::default()
        };
        let native = configure!(
            item.common,
            glory::ui::check()
                .mode(CheckMode::Radio)
                .label(item.label.clone())
                .checked(initial == item.key)
                .node_ref(reference),
            &row,
            "sapid-menu-item sapid-menu-radio",
            menu_item_style(parent)
        );
        let radio_checked = state.search_editor.as_ref().map(|_| {
            let source = control.source.clone();
            let key = item.key.clone();
            row.bond(move || source.with(|value| value == &key)).into()
        });
        let live = state.clone();
        let close = group.close;
        let weak = row.downgrade();
        let instance = owner.id();
        let mut observers = item
            .common
            .handlers
            .remove(&EventKind::CheckedChanged)
            .unwrap_or_default();
        mount_member(
            &row,
            state,
            native,
            parent,
            &mut item.common,
            &item.key,
            item.label,
            reference,
            enabled,
            semantics,
            None,
            radio_checked,
            move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    if !live.visible.try_get()? {
                        return Ok(());
                    }
                    if event == Event::CheckedChanged(true) {
                        accepted.accept(&value)?;
                        pulse.touch()?;
                        changed.emit(instance, value.clone());
                        if instance.is_alive() && close {
                            live.root_close()?;
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                    return;
                }
                observe(&mut observers, instance, event);
            },
        )?;
        content.retain(row)?;
    }
    owner.retain(content)?;
    let weak = owner.downgrade();
    let mut previous = initial;
    owner.effect(move || {
        let Some(scope) = weak.upgrade() else { return };
        let result = (|| -> Result {
            let value = selected.try_get()?;
            if dirty.take() || value != previous {
                for (key, reference) in keys.iter().zip(references.iter()) {
                    if let Some(node) = reference.try_get()? {
                        scope.patch(node, Patch::Checked(Change::Set(key == &value)))?;
                    }
                }
                previous = value;
            }
            Ok(())
        })();
        if let Err(error) = result {
            scope.report_error(error);
        }
    });
    scope.retain(owner)?;
    Ok(())
}
