//! A focus-preserving listbox over intrinsic combobox/option refinements.
use glory::style::StylePatch;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

use glory::render::{
    ChoiceCommand, ComboboxKind, Event, EventKind, FocusMode, FormControl, Layer, LayerFocus,
    LayerPlacement, Navigation, OptionSemantics, Orientation, PopupKind, Role, SelectEntry,
    SelectGroup, SelectProps, SemanticId, Semantics,
};
use glory::style::{
    Align, BorderStyle, Color, Display, Edges, FlexDirection, Justify, Length, Limit, Overflow,
    PointerEvents, Position, Style, WhiteSpace,
};
use glory::ui::{Children, IntoChildren, Result, Widget};
use glory::{Cage, Scope, Vary};

use crate::appearance::{Common, common_methods, configure};
use crate::collection::{
    Collection, CollectionLimits, MountedItem, RovingFocus, Typeahead, TypeaheadConfig,
};
use crate::composite::{self, Callback, Observers};
use crate::native_select::{NativeOption, NativeOptionGroup};
use crate::state::{Control, Value};

mod option;
pub(crate) use option::option_check;
use option::{OptionPresentation, mount_option};

enum Entry {
    Option(NativeOption),
    Group(NativeOptionGroup),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectOptionContent {
    pub leading: Option<String>,
    pub description: Option<String>,
    pub trailing: Option<String>,
}
impl SelectOptionContent {
    pub fn leading(mut self, value: impl Into<String>) -> Self {
        self.leading = Some(value.into());
        self
    }
    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = Some(value.into());
        self
    }
    pub fn trailing(mut self, value: impl Into<String>) -> Self {
        self.trailing = Some(value.into());
        self
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectCheckPosition {
    Hidden,
    #[default]
    Left,
    Right,
}
/// Read-only accepted values for passive content inside the real trigger Button.
#[derive(Clone)]
pub struct SelectTriggerContext {
    pub value: Vary<Option<String>>,
    pub label: Vary<String>,
    pub open: Vary<bool>,
}
pub struct Select {
    common: Common,
    key: String,
    entries: Vec<Entry>,
    count: usize,
    value: Value<Option<String>>,
    open: Value<bool>,
    changed: Option<Box<dyn FnMut(Option<String>)>>,
    opened: Option<Box<dyn FnMut(bool)>>,
    placeholder: String,
    clearable: bool,
    field: Option<crate::FieldControl>,
    form_name: Option<Vary<String>>,
    required: Vary<bool>,
    readonly: Vary<bool>,
    invalid: Vary<bool>,
    loading: Vary<bool>,
    option_content: BTreeMap<String, SelectOptionContent>,
    check_position: SelectCheckPosition,
    aligned_labels: bool,
    max_dropdown_height: f64,
    popup_placement: glory::render::AnchorPlacement,
    trigger_content: Option<Box<dyn FnMut(SelectTriggerContext) -> Children>>,
    empty_message: String,
}
pub fn select(key: impl Into<String>) -> Select {
    Select {
        common: Common::default(),
        key: key.into(),
        entries: Vec::new(),
        count: 0,
        value: Value::default(),
        open: Value::default(),
        changed: None,
        opened: None,
        placeholder: "Choose an option".into(),
        clearable: false,
        field: None,
        form_name: None,
        required: false.into(),
        readonly: false.into(),
        invalid: false.into(),
        loading: false.into(),
        option_content: BTreeMap::new(),
        check_position: SelectCheckPosition::Left,
        aligned_labels: true,
        max_dropdown_height: 288.0,
        trigger_content: None,
        empty_message: "No options available".into(),
        popup_placement: glory::render::AnchorPlacement {
            match_width: true,
            ..glory::render::AnchorPlacement::new(
                glory::render::AnchorSide::Bottom,
                glory::render::AnchorAlign::Start,
            )
        },
    }
}
impl Select {
    common_methods!();
    /// Customize passive trigger content without replacing its intrinsic Button,
    /// listbox relationships, focus handling or accepted state.
    pub fn trigger_content<W: Widget>(
        mut self,
        mut factory: impl FnMut(SelectTriggerContext) -> W + 'static,
    ) -> Self {
        self.trigger_content = Some(Box::new(move |context| factory(context).into_children()));
        self
    }
    pub fn empty_message(mut self, value: impl Into<String>) -> Self {
        self.empty_message = value.into();
        self
    }
    pub fn label(mut self, label: impl Into<Vary<String>>) -> Self {
        self.common.name = Some(label.into());
        self
    }
    pub fn field(mut self, field: crate::FieldControl) -> Self {
        self.common.theme = field.theme.clone();
        self.common.size = field.size;
        self.common.unstyled = field.unstyled;
        self.field = Some(field);
        self
    }
    pub fn form_name(mut self, name: impl Into<Vary<String>>) -> Self {
        self.form_name = Some(name.into());
        self
    }
    pub fn value(mut self, value: impl Into<Vary<Option<String>>>) -> Self {
        self.value.source = Some(value.into());
        self
    }
    pub fn default_value(mut self, value: Option<String>) -> Self {
        self.value.default = value;
        self
    }
    pub fn open(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.open.source = Some(value.into());
        self
    }
    pub fn default_open(mut self, value: bool) -> Self {
        self.open.default = value;
        self
    }
    pub fn on_value_change(mut self, callback: impl FnMut(Option<String>) + 'static) -> Self {
        self.changed = Some(Box::new(callback));
        self
    }
    pub fn on_open_change(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.opened = Some(Box::new(callback));
        self
    }
    pub fn placeholder(mut self, value: impl Into<String>) -> Self {
        self.placeholder = value.into();
        self
    }
    pub fn clearable(mut self, value: bool) -> Self {
        self.clearable = value;
        self
    }
    pub fn required(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.required = value.into();
        self
    }
    pub fn readonly(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.readonly = value.into();
        self
    }
    pub fn invalid(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.invalid = value.into();
        self
    }
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.loading = value.into();
        self
    }
    pub fn option_content(mut self, key: impl Into<String>, content: SelectOptionContent) -> Self {
        if self.option_content.len() <= 1024 {
            self.option_content.insert(key.into(), content);
        }
        self
    }
    /// Reserve a check column for unselected options as well as selected ones.
    pub fn with_aligned_labels(mut self, value: bool) -> Self {
        self.aligned_labels = value;
        self
    }
    pub fn check_position(mut self, value: SelectCheckPosition) -> Self {
        self.check_position = value;
        self
    }
    pub fn with_check_icon(mut self, value: bool) -> Self {
        self.check_position = if value {
            SelectCheckPosition::Left
        } else {
            SelectCheckPosition::Hidden
        };
        self
    }
    pub fn max_dropdown_height(mut self, value: f64) -> Self {
        self.max_dropdown_height = value;
        self
    }
    pub fn popup_placement(mut self, value: glory::render::AnchorPlacement) -> Self {
        self.popup_placement = value;
        self
    }
    pub fn option(mut self, value: NativeOption) -> Self {
        if self.count <= 1024 {
            self.entries.push(Entry::Option(value));
            self.count += 1;
        }
        self
    }
    pub fn options(mut self, values: impl IntoIterator<Item = NativeOption>) -> Self {
        for value in values
            .into_iter()
            .take(1025usize.saturating_sub(self.count))
        {
            self.entries.push(Entry::Option(value));
            self.count += 1;
        }
        self
    }
    pub fn group(mut self, value: NativeOptionGroup) -> Self {
        if self.count <= 1024 && self.entries.len() <= 1056 {
            self.count += value.options.len();
            self.entries.push(Entry::Group(value));
        }
        self
    }
}

struct State {
    owner: glory::core::InstanceId,
    value: Control<Option<String>>,
    selected: Cage<Option<String>>,
    open: Control<bool>,
    visible: Vary<bool>,
    editable: Vary<bool>,
    collection: Collection,
    cursor: RovingFocus,
    typeahead: RefCell<Typeahead>,
    config: Rc<SelectProps>,
    changed: Callback<Option<String>>,
    opened: Callback<bool>,
    activated: Observers,
}
impl State {
    fn opened(&self, open: bool) -> Result {
        if !self.owner.is_alive() {
            return Ok(());
        }
        if self.open.source.try_get()? != open {
            self.open.accept(&open)?;
            self.opened.emit(self.owner, open);
        }
        Ok(())
    }
    fn choose(&self, value: Option<String>) -> Result {
        if !self.editable.try_get()? {
            return Ok(());
        }
        if value.is_some() && !self.visible.try_get()? {
            return Ok(());
        }
        self.value
            .source
            .try_with(|current| validate(&self.config, current))??;
        validate(&self.config, &value)?;
        self.value.accept(&value)?;
        self.changed.emit(self.owner, value);
        if self.owner.is_alive() {
            self.opened(false)?;
        }
        Ok(())
    }
    fn current(&self) -> Result<Option<MountedItem>> {
        let current = self.cursor.current()?;
        Ok(self
            .collection
            .mounted()?
            .into_iter()
            .find(|item| Some(&item.member) == current.as_ref() && item.enabled))
    }
    fn set_current(&self, item: &MountedItem) -> Result {
        self.cursor.accept(item)
    }
    fn initial_cursor(&self) -> Result {
        if let Some(key) = self.selected.try_get()? {
            self.cursor.repair(Some(&key))
        } else {
            self.navigate(Navigation::First)
        }
    }
    fn navigate(&self, command: Navigation) -> Result {
        let items = self.collection.mounted()?;
        let destination = match command {
            Navigation::First => items.iter().find(|item| item.enabled).cloned(),
            Navigation::Last => items.iter().rev().find(|item| item.enabled).cloned(),
            _ => match self.current()? {
                Some(item) => self.cursor.destination(item.node, command)?,
                None => items.into_iter().find(|item| item.enabled),
            },
        };
        if let Some(item) = destination {
            self.set_current(&item)?;
        }
        Ok(())
    }
    fn command(&self, command: ChoiceCommand) -> Result {
        if command == ChoiceCommand::Close {
            return self.opened(false);
        }
        if !self.editable.try_get()? {
            return Ok(());
        }
        match command {
            ChoiceCommand::OpenFirst => {
                self.opened(true)?;
                self.initial_cursor()?;
            }
            ChoiceCommand::OpenLast => {
                self.opened(true)?;
                self.navigate(Navigation::Last)?;
            }
            ChoiceCommand::First => {
                self.opened(true)?;
                self.navigate(Navigation::First)?;
            }
            ChoiceCommand::Last => {
                self.opened(true)?;
                self.navigate(Navigation::Last)?;
            }
            ChoiceCommand::Previous => {
                if self.visible.try_get()? {
                    self.navigate(Navigation::Previous)?;
                } else {
                    self.opened(true)?;
                    self.navigate(Navigation::Last)?;
                }
            }
            ChoiceCommand::Next => {
                if self.visible.try_get()? {
                    self.navigate(Navigation::Next)?;
                } else {
                    self.opened(true)?;
                    self.initial_cursor()?;
                }
            }
            ChoiceCommand::Commit => {
                if self.visible.try_get()?
                    && let Some(item) = self.current()?
                {
                    self.choose(Some(item.key))?;
                } else if !self.visible.try_get()? {
                    self.opened(true)?;
                    self.initial_cursor()?;
                }
            }
            ChoiceCommand::Close => self.opened(false)?,
            ChoiceCommand::RemoveLast => {
                return Err(glory::render::Error::InvalidEvent(
                    "remove-last requires multiple selection",
                )
                .into());
            }
        }
        Ok(())
    }
    fn search(&self, text: &str, at_millis: u64) -> Result {
        if !self.editable.try_get()? {
            return Ok(());
        }
        let was_visible = self.visible.try_get()?;
        self.opened(true)?;
        if was_visible {
            self.cursor.repair(None)?;
        } else {
            self.initial_cursor()?;
        }
        if let Some(current) = self.current()? {
            let result = self.typeahead.borrow_mut().search(
                &self.collection,
                current.node,
                text,
                at_millis,
            )?;
            if let Some(item) = result {
                self.set_current(&item)?;
            }
        }
        Ok(())
    }
}
fn validate(config: &SelectProps, value: &Option<String>) -> Result {
    if let Some(value) = value
        && (value.len() > 64
            || !config
                .options()
                .any(|(option, _)| option.key.as_str() == value))
    {
        return Err(glory::render::Error::InvalidProps(
            "select value must be a known bounded option key",
        )
        .into());
    }
    Ok(())
}

impl Widget for Select {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.trigger_content.is_some() && self.common.name.is_none() && self.field.is_none() {
            return Err(glory::render::Error::InvalidProps(
                "custom select trigger requires an explicit name or Field association",
            )
            .into());
        }
        if self.count > 1024
            || self.entries.len() > 1056
            || self.option_content.len() > 1024
            || self.placeholder.len() > 256
            || self.placeholder.contains(['\0', '\r'])
            || self.empty_message.len() > 1024
            || self.empty_message.contains(['\0', '\r'])
            || !self.max_dropdown_height.is_finite()
            || !(80.0..=4096.0).contains(&self.max_dropdown_height)
        {
            return Err(
                glory::render::Error::InvalidProps("select configuration exceeds budget").into(),
            );
        }
        let trigger_id = self
            .field
            .as_ref()
            .map(|field| Ok(field.id.clone()))
            .unwrap_or_else(|| composite::id("select", &self.key, "trigger", "root"))?;
        let panel_id = composite::id("select", &self.key, "listbox", "root")?;
        let proxy_id = composite::id("select", &self.key, "proxy", "root")?;
        let entries: Result<Vec<_>> = std::mem::take(&mut self.entries)
            .into_iter()
            .map(|entry| match entry {
                Entry::Option(value) => Ok(SelectEntry::Option(value.lower()?)),
                Entry::Group(value) => Ok(SelectEntry::Group(SelectGroup {
                    label: value.label,
                    disabled: value.disabled,
                    options: value
                        .options
                        .into_iter()
                        .map(NativeOption::lower)
                        .collect::<Result<Vec<_>>>()?,
                })),
            })
            .collect();
        let config = Rc::new(SelectProps {
            entries: std::sync::Arc::new(entries?),
            ..Default::default()
        });
        config.validate()?;
        for (key, content) in &self.option_content {
            let known = config
                .options()
                .any(|(option, _)| option.key.as_str() == key);
            let valid_text = |value: &Option<String>| {
                value.as_ref().is_none_or(|value| {
                    !value.is_empty() && value.len() <= 256 && !value.contains(['\0', '\r', '\n'])
                })
            };
            if !known
                || !valid_text(&content.leading)
                || !valid_text(&content.description)
                || !valid_text(&content.trailing)
            {
                return Err(glory::render::Error::InvalidProps(
                    "select option content requires a known key and bounded single-line text",
                )
                .into());
            }
        }
        let form_name = composite::form_name(scope, &self.form_name)?;
        let value = std::mem::take(&mut self.value).mount(scope);
        let check = config.clone();
        let selected =
            composite::validated(scope, &value.source, move |value| validate(&check, value))?;
        let open = std::mem::take(&mut self.open).mount(scope);
        let enabled = self
            .field
            .as_ref()
            .map(|field| field.enabled(scope, self.common.enabled.clone()))
            .unwrap_or_else(|| self.common.enabled.clone());
        let metadata = crate::field::control_metadata(
            scope,
            self.field.as_ref(),
            self.common.name.is_some(),
            self.required.clone(),
            self.readonly.clone(),
            self.invalid.clone(),
        );
        let input_meta = metadata.clone();
        let enabled_for_edit = enabled.clone();
        let editable: Vary<bool> = scope
            .bond(move || enabled_for_edit.get() && !input_meta.get().is_some_and(|s| s.readonly))
            .into();
        let source = open.source.clone();
        let enabled_for_panel = enabled.clone();
        let visible: Vary<bool> = scope
            .bond(move || source.get() && enabled_for_panel.get())
            .into();
        let collection = Collection::new(scope, CollectionLimits::default())?;
        let cursor = RovingFocus::new(scope, collection.clone(), true)?;
        let activated = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Activate)
                .unwrap_or_default(),
        );
        let state = Rc::new(State {
            owner: scope.id(),
            value,
            selected,
            open,
            visible: visible.clone(),
            editable,
            collection,
            cursor,
            typeahead: RefCell::new(Typeahead::new(TypeaheadConfig::default())?),
            config: config.clone(),
            changed: Callback::new(self.changed.take()),
            opened: Callback::new(self.opened.take()),
            activated,
        });
        let weak = Rc::downgrade(&state);
        scope.on_cleanup(move || {
            if let Some(state) = weak.upgrade() {
                state.changed.clear();
                state.opened.clear();
                state.activated.clear();
            }
        })?;
        let trigger_ref = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let display = config.clone();
        let placeholder = std::mem::take(&mut self.placeholder);
        let current = selected;
        let label = scope.bond(move || {
            let selected = current.get();
            display
                .options()
                .find(|(option, _)| Some(option.key.as_str()) == selected.as_deref())
                .map_or_else(|| placeholder.clone(), |(option, _)| option.label.clone())
        });
        let trigger_meta = metadata.clone();
        let button_state = state.clone();
        let trigger_name = trigger_id.clone();
        let listbox_name = panel_id.clone();
        let key = self.key.clone();
        let loading_state = self.loading.clone();
        let trigger_metadata = scope.bond(move || {
            let mut value = trigger_meta.get().unwrap_or_default();
            value.id = Some(trigger_name.clone());
            value.form_control = None;
            value.combobox = Some(ComboboxKind::Select);
            value.popup = Some(PopupKind::Listbox);
            value.controls = Some(listbox_name.clone());
            value.expanded = Some(button_state.visible.get());
            value.busy = Some(loading_state.get());
            value.typeahead = true;
            value.active_descendant = if button_state.visible.get() {
                button_state
                    .current()
                    .ok()
                    .flatten()
                    .and_then(|item| composite::id("select", &key, "option", &item.key).ok())
            } else {
                None
            };
            Some(value)
        });
        let own_label_style = self.common.style.clone();
        let label_enabled = enabled.clone();
        let muted = self.common.theme.muted;
        let themed = !self.common.unstyled;
        let label_style = scope.bond(move || {
            let mut style = Style::new()
                .min_width(Length::Px(0.))
                .white_space(WhiteSpace::NoWrap)
                .overflow_x(Overflow::Hidden)
                .shrink(1.);
            if themed && label_enabled.get() && selected.with(Option::is_none) {
                style.apply_patch(StylePatch::Color(Some(
                    own_label_style.with(|own| own.get_color()).unwrap_or(muted),
                )));
            }
            style
        });
        let content = crate::input_actions::frame(scope, &self.common, "sapid-select-shell")?;
        let style = crate::input_actions::display_style(
            scope,
            &self.common,
            enabled.clone(),
            trigger_metadata.into(),
            if self.clearable { 2 } else { 1 },
        );
        self.common.style = scope
            .bond(move || {
                let mut style = style.get();
                style.apply_patch(StylePatch::Align(style.get_align().or(Some(Align::Center))));
                style.apply_patch(StylePatch::Justify(
                    style.get_justify().or(Some(Justify::Start)),
                ));
                style.apply_patch(StylePatch::Display(
                    style.get_display().or(Some(Display::Flex)),
                ));
                style.apply_patch(StylePatch::Position(
                    style.get_position().or(Some(Position::Relative)),
                ));
                style
            })
            .into();
        let mut trigger = configure!(
            self.common,
            glory::ui::button(),
            scope,
            "sapid-select",
            Style::new()
        )
        .label("")
        .enabled(enabled.clone())
        .semantics(trigger_metadata)
        .node_ref(trigger_ref);
        trigger = if let Some(mut factory) = self.trigger_content.take() {
            trigger.fill(factory(SelectTriggerContext {
                value: selected.into(),
                label: label.into(),
                open: visible.clone(),
            }))
        } else {
            trigger.fill(
                glory::ui::text()
                    .class("sapid-select-value")
                    .content(label)
                    .selectable(false)
                    .style(label_style),
            )
        };
        let loading_state = self.loading.clone();
        let loading_text = scope.bond(move || {
            if loading_state.get() {
                "…".to_owned()
            } else {
                String::new()
            }
        });
        let side = crate::input_actions::side(&self.common);
        let arrow_size = crate::input_actions::selector_size(side);
        let arrow_style = Style::new()
            .display(Display::Block)
            .pointer_events(PointerEvents::None)
            .position(Position::Absolute)
            .width(Length::Px(arrow_size))
            .height(Length::Px(arrow_size))
            .right(Length::Px((side - arrow_size) / 2. - 1.))
            .top(Length::Percent(50.))
            .margin(Edges {
                top: -arrow_size / 2.,
                bottom: 0.,
                left: 0.,
                right: 0.,
            })
            .shrink(0.);
        let arrow_loading = self.loading.clone();
        trigger = trigger.fill(
            crate::input_actions::glyph(crate::Icon::Selector, self.common.theme.muted)
                .class("sapid-select-chevron")
                .style(scope.bond(move || {
                    let mut style = arrow_style.clone();
                    if arrow_loading.get() {
                        style.apply_patch(StylePatch::Display(Some(Display::None)));
                    }
                    style
                })),
        );
        trigger = trigger.fill(
            glory::ui::text()
                .class("sapid-select-loading")
                .content(loading_text)
                .style(crate::input_actions::action_style(&self.common, 0)),
        );
        let controller = state.clone();
        let weak = scope.downgrade();
        trigger = trigger.on(EventKind::Activate, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Err(error) = (|| -> Result {
                if controller.editable.try_get()? {
                    controller.opened(!controller.visible.try_get()?)?;
                    controller.initial_cursor()?;
                }
                Ok(())
            })() {
                scope.report_error(error);
                return;
            }
            controller.activated.emit(scope.id(), event);
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let choices = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Choice)
                .unwrap_or_default(),
        );
        trigger = trigger.on(EventKind::Choice, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Event::Choice { command, .. } = &event
                && let Err(error) = controller.command(*command)
            {
                scope.report_error(error);
                return;
            }
            choices.emit(scope.id(), event);
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let searches = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Typeahead)
                .unwrap_or_default(),
        );
        trigger = trigger.on(EventKind::Typeahead, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Event::Typeahead {
                text, at_millis, ..
            } = &event
                && let Err(error) = controller.search(text, *at_millis)
            {
                scope.report_error(error);
                return;
            }
            searches.emit(scope.id(), event);
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let focus_observers = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::FocusChanged)
                .unwrap_or_default(),
        );
        trigger = trigger.on(EventKind::FocusChanged, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if event == Event::FocusChanged(false)
                && let Err(error) = controller.opened(false)
            {
                scope.report_error(error);
                return;
            }
            focus_observers.emit(scope.id(), event);
        });
        for (kind, handlers) in std::mem::take(&mut self.common.handlers) {
            let handlers = Observers::new(handlers);
            let owner = scope.id();
            trigger = trigger.on(kind, move |event| handlers.emit(owner, event));
        }
        trigger.show_in(&content)?;
        let panel_label = trigger_id.clone();
        let panel_metadata = metadata.clone();
        let placement = self.popup_placement;
        let layer = Layer {
            modal: false,
            focus: LayerFocus::Preserve,
            placement: LayerPlacement::Anchor(placement),
            anchor: Some(trigger_id),
            initial_focus: None,
            return_focus: None,
            ..Default::default()
        };
        let panel_visible = visible.clone();
        let listbox_name = panel_id.clone();
        let panel_meta = scope.bond(move || {
            Some(Box::new(Semantics {
                id: Some(listbox_name.clone()),
                labelled_by: panel_metadata
                    .get()
                    .and_then(|metadata| metadata.labelled_by)
                    .or_else(|| Some(panel_label.clone())),
                navigation: Some(Orientation::Vertical),
                hidden: !panel_visible.get(),
                layer: Some(layer.clone()),
                ..Default::default()
            }))
        });
        let panel_ref = scope.cage(None);
        let controller = state.clone();
        let weak = scope.downgrade();
        let mut panel_style = Style::new()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_width(Length::Px(if self.popup_placement.match_width {
                0.
            } else {
                180.
            }))
            .max_height(Limit::Px(self.max_dropdown_height))
            .overflow_y(Overflow::Auto);
        if !self.common.unstyled {
            panel_style.apply_patch(StylePatch::Background(Some(self.common.theme.surface)));
            panel_style = panel_style
                .padding(Edges::all(4.0))
                .border_width(Edges::all(1.0))
                .border_style(BorderStyle::Solid)
                .border_color(self.common.theme.border)
                .radius(6.0);
        }
        glory::ui::view()
            .role(Role::Listbox)
            .semantics(panel_meta)
            .node_ref(panel_ref)
            .class(format!(
                "sapid-select-listbox {}",
                self.common.theme.class()
            ))
            .style(panel_style)
            .on(EventKind::Dismiss, move |_| {
                if let Some(scope) = weak.upgrade()
                    && let Err(error) = controller.opened(false)
                {
                    scope.report_error(error);
                }
            })
            .show_in(&content)?;
        let panel_node = panel_ref.get().ok_or(glory::ui::Error::Gone)?;
        let items_scope = scope.child_in(panel_node)?;
        if config.options().next().is_none() {
            glory::ui::text()
                .class("sapid-select-empty")
                .content(self.empty_message.clone())
                .style(
                    Style::new()
                        .padding(Edges::all(8.))
                        .color(self.common.theme.muted),
                )
                .show_in(&items_scope)?;
        }
        let option_class = format!("sapid-select-option {}", self.common.theme.class());
        let option_base_style = if self.common.unstyled {
            Style::new()
        } else {
            self.common
                .theme
                .control(self.common.size)
                .border_width(Edges::all(0.0))
                .background(Color(0, 0, 0, 0))
        };
        let initial_selected = selected.get_untracked();
        let initial_active = state.cursor.current().ok().flatten();
        let option_total = config.options().count();
        let mut selected_slots = HashMap::with_capacity(option_total);
        let mut active_slots = Vec::with_capacity(option_total);
        for entry in config.entries.iter() {
            match entry {
                SelectEntry::Option(option) => mount_option(
                    &items_scope,
                    &state,
                    option,
                    false,
                    OptionPresentation {
                        key: &self.key,
                        owner: &panel_id,
                        common: &self.common,
                        option_class: &option_class,
                        base_style: &option_base_style,
                        content: self.option_content.get(option.key.as_str()),
                        check_position: self.check_position,
                        aligned_labels: self.aligned_labels,
                        initial_selected: initial_selected.as_deref(),
                        initial_active: initial_active.as_ref(),
                    },
                    &mut selected_slots,
                    &mut active_slots,
                )?,
                entry => {
                    let SelectEntry::Group(group) = entry else {
                        continue;
                    };
                    let reference = scope.cage(None);
                    glory::ui::view()
                        .role(Role::Group)
                        .name(group.label.clone())
                        .style(
                            Style::new()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column),
                        )
                        .node_ref(reference)
                        .fill(glory::ui::text().content(group.label.clone()))
                        .show_in(&items_scope)?;
                    let group_scope =
                        scope.child_in(reference.get().ok_or(glory::ui::Error::Gone)?)?;
                    for option in &group.options {
                        mount_option(
                            &group_scope,
                            &state,
                            option,
                            group.disabled,
                            OptionPresentation {
                                key: &self.key,
                                owner: &panel_id,
                                common: &self.common,
                                option_class: &option_class,
                                base_style: &option_base_style,
                                content: self.option_content.get(option.key.as_str()),
                                check_position: self.check_position,
                                aligned_labels: self.aligned_labels,
                                initial_selected: initial_selected.as_deref(),
                                initial_active: initial_active.as_ref(),
                            },
                            &mut selected_slots,
                            &mut active_slots,
                        )?;
                    }
                    items_scope.retain(group_scope)?;
                }
            }
        }
        let mut prev_selected = initial_selected;
        scope.structural(move || {
            let next = selected.get();
            if next == prev_selected {
                return;
            }
            if let Some(old) = prev_selected.take()
                && let Some(slot) = selected_slots.get(&old)
            {
                let _ = slot.try_revise(|v| *v = false);
            }
            if let Some(cur) = next.as_ref()
                && let Some(slot) = selected_slots.get(cur)
            {
                let _ = slot.try_revise(|v| *v = true);
            }
            prev_selected = next;
        });
        let cursor_state = state.clone();
        let mut prev_active = initial_active;
        scope.structural(move || {
            let next = cursor_state.cursor.current().ok().flatten();
            if next == prev_active {
                return;
            }
            if let Some(old) = prev_active.take()
                && let Some((_, slot)) = active_slots.iter().find(|(m, _)| m == &old)
            {
                let _ = slot.try_revise(|v| *v = false);
            }
            if let Some(cur) = next.as_ref()
                && let Some((_, slot)) = active_slots.iter().find(|(m, _)| m == cur)
            {
                let _ = slot.try_revise(|v| *v = true);
            }
            prev_active = next;
        });
        content.retain(items_scope)?;
        let form_meta = metadata;
        let proxy_meta = scope.bond(move || {
            let value = form_meta.get();
            Some(Box::new(Semantics {
                id: Some(proxy_id.clone()),
                form_control: form_name
                    .as_ref()
                    .map(|name| FormControl {
                        name: name.get(),
                        value: None,
                    })
                    .or_else(|| value.and_then(|s| s.form_control)),
                ..Default::default()
            }))
        });
        let hidden = scope.cage(None);
        glory::ui::view()
            .semantics(Some(Box::new(Semantics {
                hidden: true,
                ..Default::default()
            })))
            .node_ref(hidden)
            .show_in(&content)?;
        let proxy_scope = scope.child_in(hidden.get().ok_or(glory::ui::Error::Gone)?)?;
        let selection = scope.bond(move || {
            selected
                .get()
                .into_iter()
                .map(|key| SemanticId::new(key).expect("validated option key"))
                .collect::<Vec<_>>()
        });
        glory::ui::select()
            .configuration((*config).clone())
            .selected(selection)
            .enabled(enabled)
            .semantics(proxy_meta)
            .show_in(&proxy_scope)?;
        content.retain(proxy_scope)?;
        if self.clearable {
            let controller = state.clone();
            let weak = scope.downgrade();
            let editable = state.editable.clone();
            let can_clear = scope.bond(move || editable.get() && selected.with(Option::is_some));
            let style = crate::input_actions::action_style(&self.common, 1);
            glory::ui::button()
                .label("")
                .name("Clear selection")
                .class("sapid-select-clear")
                .fill(crate::input_actions::glyph(
                    crate::Icon::Close,
                    self.common.theme.muted,
                ))
                .style(scope.bond(move || {
                    let mut style = style.clone();
                    if selected.with(Option::is_none) {
                        style.apply_patch(StylePatch::Display(Some(Display::None)));
                    }
                    style
                }))
                .enabled(can_clear)
                .on(EventKind::Activate, move |event| {
                    let Some(scope) = weak.upgrade() else { return };
                    if let Err(error) = controller.choose(None) {
                        scope.report_error(error);
                        return;
                    }
                    if controller.owner.is_alive()
                        && let Err(error) = composite::focus_node(&scope, trigger_ref.get())
                    {
                        scope.report_error(error);
                        return;
                    }
                    controller.activated.emit(scope.id(), event);
                })
                .show_in(&content)?;
        }
        let controller = state.clone();
        let weak = scope.downgrade();
        let mut previous_selected = selected.get();
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let current = selected.try_get()?;
                let changed = current != previous_selected;
                previous_selected = current;
                if !controller.visible.try_get()? {
                    controller.typeahead.borrow_mut().clear();
                    controller.initial_cursor()?;
                } else if changed || controller.current()?.is_none() {
                    controller.initial_cursor()?;
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let mut revealed = None;
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let current = if controller.visible.try_get()? {
                    controller.current()?.map(|item| item.node)
                } else {
                    None
                };
                if current != revealed {
                    revealed = current;
                    if let Some(node) = current
                        && scope.capabilities()?.scroll
                    {
                        scope.action(glory::render::Action::RevealOption { node })?;
                    }
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        scope.retain(content)?;
        scope.retain(state)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
