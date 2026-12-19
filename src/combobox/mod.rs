//! An editable combobox retaining the host Input editing protocol.
use glory::style::StylePatch;
use std::{
    cell::Cell,
    collections::{BTreeMap, HashMap, HashSet},
    rc::{Rc, Weak},
};

use glory::render::{
    ChoiceCommand, ComboboxKind, Event, EventKind, FocusMode, FormControl, Layer, LayerFocus,
    LayerPlacement, Navigation, OptionSemantics, Orientation, PopupKind, Props, Role, SelectEntry,
    SelectGroup, SelectProps, SemanticId, Semantics,
};
use glory::style::{
    Align, BorderStyle, Color, Display, Edges, FlexDirection, Length, Limit, Overflow, Style,
};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};

use crate::appearance::{Common, common_methods, configure};
use crate::collection::{
    Collection, CollectionLimits, CollectionMember, HighlightSlots, MountedItem, RovingFocus,
};
use crate::composite::{self, Callback, Observers};
use crate::native_select::{NativeOption, NativeOptionGroup};
use crate::state::{Control, Dirty, Value};

mod option;
use option::{OptionPresentation, mount_option};

pub const MAX_COMBOBOX_SEARCH_BYTES: usize = 4096;
pub const MAX_MULTI_SELECT_VALUES: usize = 256;
const MAX_CUSTOM_OPTION_ROWS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComboboxFilter {
    #[default]
    Contains,
    Prefix,
    None,
}
struct FilterLabel(String);
impl FilterLabel {
    fn new(label: &str) -> Self {
        Self(label.to_lowercase())
    }
}
impl ComboboxFilter {
    fn matches(self, label: &FilterLabel, query: &str) -> bool {
        match self {
            Self::None => true,
            Self::Contains => label.0.contains(query),
            Self::Prefix => label.0.starts_with(query),
        }
    }
}
enum Entry {
    Option(NativeOption),
    Group(NativeOptionGroup),
}

pub struct Combobox {
    kind: ComboboxKind,
    common: Common,
    key: String,
    entries: Vec<Entry>,
    count: usize,
    value: Value<Option<String>>,
    values: Value<Vec<String>>,
    search: Value<String>,
    explicit_search: bool,
    inline_list: bool,
    open: Value<bool>,
    changed: Option<Box<dyn FnMut(Option<String>)>>,
    values_changed: Option<Box<dyn FnMut(Vec<String>)>>,
    ready: Option<Box<dyn FnMut(MultiSelectHandle)>>,
    searched: Option<Box<dyn FnMut(String)>>,
    committed: Option<Box<dyn FnMut(String)>>,
    opened: Option<Box<dyn FnMut(bool)>>,
    filter: ComboboxFilter,
    empty: String,
    header: Option<String>,
    footer: Option<String>,
    empty_group_message: Option<String>,
    field: Option<crate::FieldControl>,
    form_name: Option<Vary<String>>,
    required: Vary<bool>,
    readonly: Vary<bool>,
    invalid: Vary<bool>,
    max_values: usize,
    hide_picked_options: bool,
    clearable: bool,
    clear_label: String,
    disclosure_label: String,
    placeholder: Option<Vary<String>>,
    visible_limit: usize,
    virtualized: bool,
    select_first_on_change: bool,
    auto_select_on_blur: bool,
    loading: Vary<bool>,
    loading_left: bool,
    check_position: Option<crate::SelectCheckPosition>,
    aligned_labels: bool,
    option_content: BTreeMap<String, crate::SelectOptionContent>,
}
pub fn combobox(key: impl Into<String>) -> Combobox {
    Combobox {
        check_position: None,
        aligned_labels: false,
        option_content: BTreeMap::new(),
        kind: ComboboxKind::Editable,
        common: Common::default(),
        key: key.into(),
        entries: Vec::new(),
        count: 0,
        value: Value::default(),
        values: Value::default(),
        search: Value::default(),
        explicit_search: false,
        inline_list: false,
        open: Value::default(),
        changed: None,
        values_changed: None,
        ready: None,
        searched: None,
        committed: None,
        opened: None,
        filter: ComboboxFilter::default(),
        empty: "No matching options".into(),
        header: None,
        footer: None,
        empty_group_message: None,
        field: None,
        form_name: None,
        required: false.into(),
        readonly: false.into(),
        invalid: false.into(),
        max_values: MAX_MULTI_SELECT_VALUES,
        hide_picked_options: false,
        clearable: false,
        clear_label: "Clear selection".into(),
        disclosure_label: "Show options".into(),
        placeholder: None,
        visible_limit: 1024,
        virtualized: false,
        select_first_on_change: false,
        auto_select_on_blur: false,
        loading: false.into(),
        loading_left: false,
    }
}
impl Combobox {
    pub(crate) fn disclosure_label(mut self, value: String) -> Self {
        self.disclosure_label = value;
        self
    }

    /// Bounded passive option adornments; filtering and the accessible name use
    /// the original option label, independently from descriptive content. At most
    /// 256 embellished rows fit alongside all 1024 finite option declarations.
    pub fn check_position(mut self, value: crate::SelectCheckPosition) -> Self {
        self.check_position = Some(value);
        self
    }
    pub fn with_aligned_labels(mut self, value: bool) -> Self {
        self.aligned_labels = value;
        self
    }
    pub fn option_content(
        mut self,
        key: impl Into<String>,
        content: crate::SelectOptionContent,
    ) -> Self {
        if self.option_content.len() <= MAX_CUSTOM_OPTION_ROWS {
            self.option_content.insert(key.into(), content);
        }
        self
    }

    pub fn placeholder(mut self, value: impl Into<Vary<String>>) -> Self {
        self.placeholder = Some(value.into());
        self
    }
    pub(crate) fn max_values(mut self, maximum: usize) -> Self {
        self.max_values = maximum;
        self
    }
    pub(crate) fn hide_picked_options(mut self, hide: bool) -> Self {
        self.hide_picked_options = hide;
        self
    }
    pub(crate) fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }
    pub(crate) fn clear_label(mut self, label: String) -> Self {
        self.clear_label = label;
        self
    }
    pub(crate) fn autocomplete(mut self) -> Self {
        self.kind = ComboboxKind::Autocomplete;
        self
    }
    pub(crate) fn visible_limit(mut self, limit: usize) -> Self {
        self.visible_limit = limit;
        self
    }
    pub fn select_first_on_change(mut self, value: bool) -> Self {
        self.select_first_on_change = value;
        self
    }
    pub(crate) fn auto_select_on_blur(mut self, value: bool) -> Self {
        self.auto_select_on_blur = value;
        self
    }
    /// Marks the editor busy and mounts a decorative loading indicator.
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.loading = value.into();
        self
    }
    pub(crate) fn loading_position(mut self, left: bool) -> Self {
        self.loading_left = left;
        self
    }
    pub(crate) fn multiple(mut self) -> Self {
        self.kind = ComboboxKind::Multiple;
        self
    }
    pub(crate) fn values(mut self, values: impl Into<Vary<Vec<String>>>) -> Self {
        self.values.source = Some(values.into());
        self
    }
    pub(crate) fn default_values(mut self, values: Vec<String>) -> Self {
        self.values.default = values;
        self
    }
    pub(crate) fn on_values_change(mut self, callback: impl FnMut(Vec<String>) + 'static) -> Self {
        self.values_changed = Some(Box::new(callback));
        self
    }
    pub(crate) fn on_multiple_ready(
        mut self,
        callback: impl FnMut(MultiSelectHandle) + 'static,
    ) -> Self {
        self.ready = Some(Box::new(callback));
        self
    }
    common_methods!();
    pub fn label(mut self, value: impl Into<Vary<String>>) -> Self {
        self.common.name = Some(value.into());
        self
    }
    pub fn field(mut self, field: crate::FieldControl) -> Self {
        self.common.theme = field.theme.clone();
        self.common.size = field.size;
        self.common.unstyled = field.unstyled;
        self.field = Some(field);
        self
    }
    pub fn form_name(mut self, value: impl Into<Vary<String>>) -> Self {
        self.form_name = Some(value.into());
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
    pub fn search(mut self, value: impl Into<Vary<String>>) -> Self {
        self.search.source = Some(value.into());
        self.explicit_search = true;
        self
    }
    pub fn default_search(mut self, value: impl Into<String>) -> Self {
        self.search.default = value.into();
        self.explicit_search = true;
        self
    }
    /// Render options in the layout of an enclosing surface that already handles positioning.
    pub fn inline_list(mut self, value: bool) -> Self {
        self.inline_list = value;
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
    pub fn on_search_change(mut self, callback: impl FnMut(String) + 'static) -> Self {
        self.searched = Some(Box::new(callback));
        self
    }
    pub fn on_search_commit(mut self, callback: impl FnMut(String) + 'static) -> Self {
        self.committed = Some(Box::new(callback));
        self
    }
    pub fn on_open_change(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.opened = Some(Box::new(callback));
        self
    }
    pub fn filter(mut self, value: ComboboxFilter) -> Self {
        self.filter = value;
        self
    }
    /// Mount a scrolling window of fixed-height, ungrouped options. All matches
    /// remain available to the keyboard, including options outside the viewport.
    pub fn virtualized(mut self, value: bool) -> Self {
        self.virtualized = value;
        self
    }
    /// Caps the number of matching options mounted as visible results.
    /// The complete declaration remains bounded to 1024 options.
    pub fn limit(mut self, value: usize) -> Self {
        self.visible_limit = value;
        self
    }
    /// Places the loading indicator before the text when `left` is true.
    pub fn loading_left(mut self, left: bool) -> Self {
        self.loading_left = left;
        self
    }
    pub fn header(mut self, content: impl Into<String>) -> Self {
        self.header = Some(content.into());
        self
    }
    pub fn footer(mut self, content: impl Into<String>) -> Self {
        self.footer = Some(content.into());
        self
    }
    pub fn empty_group_message(mut self, content: impl Into<String>) -> Self {
        self.empty_group_message = Some(content.into());
        self
    }
    pub fn empty_message(mut self, value: impl Into<String>) -> Self {
        self.empty = value.into();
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

fn invalid(message: &'static str) -> glory::ui::Error {
    glory::render::Error::InvalidProps(message).into()
}
fn validate_search(value: &str) -> Result {
    if value.len() > MAX_COMBOBOX_SEARCH_BYTES || value.contains(['\0', '\r', '\n']) {
        return Err(invalid(
            "combobox search must be bounded canonical single-line text",
        ));
    }
    Ok(())
}
fn validate_value(config: &SelectProps, value: &Option<String>) -> Result {
    if let Some(value) = value
        && (value.len() > 64
            || !config
                .options()
                .any(|(option, _)| option.key.as_str() == value))
    {
        return Err(invalid("combobox value must be a known bounded option key"));
    }
    Ok(())
}
fn validate_values(config: &SelectProps, values: &[String]) -> Result {
    if values.len() > MAX_MULTI_SELECT_VALUES {
        return Err(invalid("multiple selection exceeds 256 selected keys"));
    }
    if values.is_empty() {
        return Ok(());
    }
    let known: HashSet<&str> = config
        .options()
        .map(|(option, _)| option.key.as_str())
        .collect();
    let mut seen = HashSet::with_capacity(values.len());
    for key in values {
        if key.len() > 64 || !seen.insert(key.as_str()) || !known.contains(key.as_str()) {
            return Err(invalid(
                "multiple selection requires unique known bounded keys",
            ));
        }
    }
    Ok(())
}
fn query_for(
    config: &SelectProps,
    search: &str,
    selected: Option<&str>,
    kind: ComboboxKind,
) -> String {
    if selected.is_some_and(|key| {
        config.options().any(|(option, _)| {
            option.key.as_str() == key
                && if kind == ComboboxKind::Autocomplete {
                    option.value == search
                } else {
                    option.label == search
                }
        })
    }) {
        String::new()
    } else {
        search.to_lowercase()
    }
}

/// Ordered declaration indices and positions in the filtered, limited result.
#[derive(Clone, Default, PartialEq)]
struct Matches {
    rows: Vec<usize>,
}
impl Matches {
    fn position(&self, declarations: &HashMap<String, usize>, key: &str) -> Option<usize> {
        self.rows.binary_search(declarations.get(key)?).ok()
    }
}

#[derive(Clone, Copy)]
struct OptionWindow {
    active: Cage<Option<String>>,
    viewport: Cage<(f64, f64)>,
    row_height: f64,
}

struct State {
    scope: glory::ui::WeakScope,
    disclosure_focus: std::cell::Cell<bool>,
    kind: ComboboxKind,
    owner: glory::core::InstanceId,
    value: Control<Option<String>>,
    selected: Cage<Option<String>>,
    multiple: Option<Multiple>,
    search: Control<String>,
    accepted_search: Cage<String>,
    query: Cage<String>,
    composing: Cage<bool>,
    dirty: Dirty,
    open: Control<bool>,
    visible: Vary<bool>,
    editable: Vary<bool>,
    collection: Collection,
    cursor: RovingFocus,
    active_slots: HighlightSlots,
    window_members: Option<Rc<std::cell::RefCell<HashMap<String, CollectionMember>>>>,
    config: Rc<SelectProps>,
    folded: Rc<[std::cell::OnceCell<FilterLabel>]>,
    declarations: HashMap<String, usize>,
    filter: ComboboxFilter,
    changed: Callback<Option<String>>,
    searched: Callback<String>,
    committed: Callback<String>,
    opened: Callback<bool>,
    activated: Observers,
    matches: glory::Bond<Matches>,
    window: Option<OptionWindow>,
    select_first_on_change: bool,
    auto_select_on_blur: bool,
}
struct Multiple {
    values: Control<Vec<String>>,
    selected: Cage<Vec<String>>,
    selected_set: glory::Bond<Rc<HashSet<String>>>,
    changed: Callback<Vec<String>>,
    proposing: Cell<bool>,
    maximum: usize,
    hide_picked: bool,
}
impl Multiple {
    fn propose(&self, owner: glory::core::InstanceId, values: Vec<String>) -> Result {
        // Callback::emit temporarily takes the FnMut. A nested proposal would
        // otherwise change local state without delivering its notification.
        if self.proposing.replace(true) {
            return Err(invalid("reentrant multiple selection change"));
        }
        struct Reset<'a>(&'a Cell<bool>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let _reset = Reset(&self.proposing);
        self.values.accept(&values)?;
        self.changed.emit(owner, values);
        Ok(())
    }
}
/// A command handle retains no Scope or controller Owner.
/// Changes proposed from inside this control's own values callback are rejected.
#[derive(Clone)]
pub struct MultiSelectHandle(Weak<State>);
impl MultiSelectHandle {
    /// Append enabled options matching the current filter. Existing selections
    /// outside the filter stay selected; an over-budget proposal rejects whole.
    pub fn select_all(&self) -> Result {
        self.0
            .upgrade()
            .filter(|state| state.owner.is_alive())
            .ok_or(glory::ui::Error::Gone)?
            .select_all(false)
    }
    /// Propose an empty selection without editing the search text.
    pub fn clear_all(&self) -> Result {
        self.0
            .upgrade()
            .filter(|state| state.owner.is_alive())
            .ok_or(glory::ui::Error::Gone)?
            .select_all(true)
    }
}
impl State {
    fn focus_editor(&self, node: Option<glory::render::NodeId>) -> Result {
        if !self.owner.is_alive() || !self.editable.try_get()? || self.composing.try_get()? {
            return Ok(());
        }

        if let Some(scope) = self.scope.upgrade() {
            composite::focus_node(&scope, node)?;
        }
        Ok(())
    }

    fn option_visible(&self, key: &str) -> bool {
        self.matches
            .with(|matches| matches.position(&self.declarations, key).is_some())
    }
    // Windowed rows use declaration order, independent of node mount order.
    fn flat_option(&self, row: usize) -> &glory::render::SelectOption {
        match &self.config.entries[row] {
            SelectEntry::Option(option) => option,
            _ => {
                unreachable!("validated flat option list")
            }
        }
    }
    fn window_cursor(
        &self,
        window: OptionWindow,
        preferred: Option<&str>,
        command: Option<Navigation>,
    ) {
        self.matches.with(|matches| {
            let current = window.active.get();
            let enabled = |i: usize| {
                let option = self.flat_option(matches.rows[i]);
                !option.disabled && self.option_admitted(option.key.as_str())
            };
            let index = |key: &str| {
                matches
                    .position(&self.declarations, key)
                    .filter(|&i| enabled(i))
            };
            let old = current.as_deref().and_then(index);
            let next = match command {
                Some(command) => composite::destination_by(
                    old.unwrap_or(0),
                    if old.is_none() && command == Navigation::Next {
                        Navigation::First
                    } else {
                        command
                    },
                    matches.rows.len(),
                    true,
                    enabled,
                ),
                None => preferred
                    .and_then(index)
                    .or(old)
                    .or_else(|| (0..matches.rows.len()).find(|&i| enabled(i))),
            };
            let key = next.map(|i| self.flat_option(matches.rows[i]).key.as_str().to_owned());
            if key != current {
                window.active.revise(|active| *active = key);
            }
        });
    }
    fn option_admitted(&self, key: &str) -> bool {
        self.multiple.as_ref().is_none_or(|multiple| {
            multiple
                .selected_set
                .with(|values| values.len() < multiple.maximum || values.contains(key))
        })
    }
    fn select_all(&self, clear: bool) -> Result {
        if !self.editable.try_get()? || self.composing.try_get()? {
            return Err(invalid(
                "multiple commands require an enabled editable control outside composition",
            ));
        }
        let multiple = self
            .multiple
            .as_ref()
            .ok_or_else(|| invalid("multiple selection required"))?;
        let mut values = self.values()?;
        if clear {
            if values.is_empty() {
                return Ok(());
            }
            values.clear();
        } else {
            let query = self.search.source.try_with(|search| {
                validate_search(search)?;
                Ok::<_, glory::ui::Error>(search.to_lowercase())
            })??;
            let mut seen: HashSet<String> = values.iter().cloned().collect();
            for (index, (option, group_disabled)) in self.config.options().enumerate() {
                if !option.disabled
                    && !group_disabled
                    && self.filter.matches(
                        self.folded[index].get_or_init(|| FilterLabel::new(&option.label)),
                        &query,
                    )
                    && !seen.contains(option.key.as_str())
                {
                    if values.len() == multiple.maximum {
                        return Err(invalid(
                            "multiple select-all exceeds configured selection limit",
                        ));
                    }
                    let key = option.key.as_str().to_owned();
                    seen.insert(key.clone());
                    values.push(key);
                }
            }
            if multiple
                .values
                .source
                .try_with(|current| *current == values)?
            {
                return Ok(());
            }
        }
        multiple.propose(self.owner, values)
    }
    fn values(&self) -> Result<Vec<String>> {
        let multiple = self
            .multiple
            .as_ref()
            .ok_or_else(|| invalid("multiple selection required"))?;
        multiple.values.source.try_with(|values| {
            if values.len() > multiple.maximum {
                return Err(invalid(
                    "multiple selection exceeds configured selection limit",
                ));
            }
            validate_values(&self.config, values)?;
            Ok::<_, glory::ui::Error>(values.clone())
        })?
    }
    fn remove(&self, key: &str) -> Result {
        if !self.owner.is_alive() || !self.editable.try_get()? || self.composing.try_get()? {
            return Ok(());
        }
        let mut values = self.values()?;
        let Some(index) = values.iter().position(|value| value == key) else {
            return Ok(());
        };
        values.remove(index);
        let multiple = self.multiple.as_ref().expect("validated multiple mode");
        multiple.propose(self.owner, values)
    }
    fn clear_autocomplete(&self) -> Result {
        if self.kind != ComboboxKind::Autocomplete
            || !self.owner.is_alive()
            || !self.editable.try_get()?
            || self.composing.try_get()?
        {
            return Ok(());
        }
        let selected = self.value.source.try_get()?;
        let search = self.search.source.try_with(|value| {
            validate_search(value)?;
            Ok::<_, glory::ui::Error>(value.clone())
        })??;
        if selected.is_none() && search.is_empty() {
            return Ok(());
        }
        if selected.is_some() {
            self.value.accept(&None)?;
            self.changed.emit(self.owner, None);
        }
        if self.owner.is_alive() && !search.is_empty() {
            self.search.accept(&String::new())?;
            self.dirty.touch()?;
            self.searched.emit(self.owner, String::new());
        }
        if self.owner.is_alive() {
            self.finalize_search(false)?;
            self.opened(true)?;
            self.initial_cursor()?;
        }
        Ok(())
    }
    fn opened(&self, value: bool) -> Result {
        if !value {
            self.disclosure_focus.set(false);
        }
        if self.owner.is_alive() && self.open.source.try_get()? != value {
            self.open.accept(&value)?;
            self.opened.emit(self.owner, value);
        }
        Ok(())
    }
    fn current(&self) -> Result<Option<MountedItem>> {
        if let Some(window) = self.window {
            let active = window.active.try_get()?;
            return Ok(self
                .collection
                .mounted()?
                .into_iter()
                .find(|i| i.enabled && Some(&i.key) == active.as_ref()));
        }
        let current = self.cursor.current()?;
        Ok(self
            .collection
            .mounted()?
            .into_iter()
            .find(|item| item.enabled && Some(&item.member) == current.as_ref()))
    }
    fn active_key(&self) -> Result<Option<String>> {
        if let Some(window) = self.window {
            let key = window.active.try_get()?;
            return Ok(key.filter(|key| self.option_visible(key) && self.option_admitted(key)));
        }
        Ok(self.current()?.map(|item| item.key))
    }
    fn initial_cursor(&self) -> Result {
        self.repair_cursor(self.selected.try_get()?.as_deref())
    }
    fn repair_cursor(&self, preferred: Option<&str>) -> Result {
        if let Some(window) = self.window {
            self.window_cursor(window, preferred, None);
            Ok(())
        } else {
            self.cursor.repair(preferred)
        }
    }
    fn navigate(&self, command: Navigation) -> Result {
        if let Some(window) = self.window {
            self.window_cursor(window, None, Some(command));
            return Ok(());
        }
        let items = self.collection.mounted()?;
        let next = match command {
            Navigation::First => items.iter().find(|item| item.enabled).cloned(),
            Navigation::Last => items.iter().rev().find(|item| item.enabled).cloned(),
            _ => match self.current()? {
                Some(item) => self.cursor.destination(item.node, command)?,
                None => items.into_iter().find(|item| item.enabled),
            },
        };
        if let Some(item) = next {
            self.cursor.accept(&item)?;
        }
        Ok(())
    }
    fn finalize_search(&self, edited: bool) -> Result {
        if !self.owner.is_alive() || self.composing.try_get()? {
            return Ok(());
        }
        let search = self.search.source.try_with(|value| {
            validate_search(value)?;
            Ok::<_, glory::ui::Error>(value.clone())
        })??;
        let selected = self.value.source.try_with(|value| {
            validate_value(&self.config, value)?;
            Ok::<_, glory::ui::Error>(value.clone())
        })??;
        let query = query_for(&self.config, &search, selected.as_deref(), self.kind);
        if self.query.try_with(|value| *value != query)? {
            self.query.try_revise(|value| *value = query)?;
        }
        // A selected option may be refused independently from its accepted search
        // text. Only an actual editor change proposes clearing a mismatched key.
        if edited
            && self.editable.try_get()?
            && selected.as_ref().is_some_and(|key| {
                self.config.options().any(|(option, _)| {
                    option.key.as_str() == key
                        && if self.kind == ComboboxKind::Autocomplete {
                            option.value != search
                        } else {
                            option.label != search
                        }
                })
            })
        {
            self.value.accept(&None)?;
            self.changed.emit(self.owner, None);
        }
        Ok(())
    }
    fn edit(&self, value: String, composing: bool, commit: bool) -> Result {
        if !self.editable.try_get()? {
            return Ok(());
        }
        self.dirty.touch()?;
        validate_search(&value)?;
        let changed = self.search.source.try_with(|current| {
            validate_search(current)?;
            Ok::<_, glory::ui::Error>(current != &value)
        })??;
        self.composing.try_revise(|current| *current = composing)?;
        self.search.accept(&value)?;
        if commit {
            self.committed.emit(self.owner, value);
        } else {
            self.searched.emit(self.owner, value);
        }
        if self.owner.is_alive() {
            self.finalize_search(true)?;
            if !commit && changed {
                self.opened(true)?;
                if self.select_first_on_change {
                    self.navigate(Navigation::First)?;
                }
            }
        }
        Ok(())
    }
    fn blur(&self) -> Result {
        if self.kind == ComboboxKind::Autocomplete
            && self.auto_select_on_blur
            && let Some(key) = self.active_key()?
        {
            return self.choose_with_visibility(&key, false);
        }
        self.opened(false)
    }
    fn choose(&self, key: &str) -> Result {
        self.choose_with_visibility(key, true)
    }
    fn choose_with_visibility(&self, key: &str, require_visible: bool) -> Result {
        if !self.editable.try_get()?
            || self.composing.try_get()?
            || (require_visible && !self.visible.try_get()?)
        {
            return Ok(());
        }
        // A queued keyboard commit can follow a seek before the new row mounts.
        let allowed = if let Some(window) = self.window {
            self.option_visible(key)
                && self.option_admitted(key)
                && (window.active.with(|active| active.as_deref() == Some(key))
                    || self
                        .collection
                        .mounted()?
                        .iter()
                        .any(|item| item.key == key && item.enabled))
        } else {
            self.collection
                .mounted()?
                .iter()
                .any(|item| item.key == key && item.enabled)
        };
        if !allowed {
            return Ok(());
        }
        self.value
            .source
            .try_with(|value| validate_value(&self.config, value))??;
        let Some((option, group_disabled)) = self
            .config
            .options()
            .find(|(option, _)| option.key.as_str() == key)
        else {
            return Err(invalid("unknown combobox option"));
        };
        if option.disabled || group_disabled {
            return Ok(());
        }
        if let Some(multiple) = &self.multiple {
            let mut values = self.values()?;
            if let Some(index) = values.iter().position(|value| value == key) {
                values.remove(index);
            } else if values.len() < multiple.maximum {
                values.push(key.to_owned());
            } else {
                return Ok(());
            }
            multiple.propose(self.owner, values)?;
            if self.owner.is_alive() {
                self.search.accept(&String::new())?;
                self.dirty.touch()?;
                self.searched.emit(self.owner, String::new());
            }
            if self.owner.is_alive() {
                self.finalize_search(false)?;
            }
            return Ok(());
        }
        let value = Some(key.to_owned());
        let search = if self.kind == ComboboxKind::Autocomplete {
            option.value.clone()
        } else {
            option.label.clone()
        };
        self.value.accept(&value)?;
        self.search.accept(&search)?;
        self.dirty.touch()?;
        self.changed.emit(self.owner, value);
        if self.owner.is_alive() {
            self.searched.emit(self.owner, search);
        }
        if self.owner.is_alive() {
            self.finalize_search(false)?;
            self.opened(false)?;
        }
        Ok(())
    }
    fn command(&self, command: ChoiceCommand) -> Result {
        if command == ChoiceCommand::Close {
            return self.opened(false);
        }
        if !self.editable.try_get()? || self.composing.try_get()? {
            return Ok(());
        }
        match command {
            ChoiceCommand::OpenFirst | ChoiceCommand::Next => {
                if self.visible.try_get()? {
                    self.navigate(Navigation::Next)?;
                } else {
                    self.opened(true)?;
                    self.initial_cursor()?;
                }
            }
            ChoiceCommand::OpenLast | ChoiceCommand::Previous => {
                if self.visible.try_get()? {
                    self.navigate(Navigation::Previous)?;
                } else {
                    self.opened(true)?;
                    self.navigate(Navigation::Last)?;
                }
            }
            ChoiceCommand::First => {
                self.opened(true)?;
                self.navigate(Navigation::First)?;
            }
            ChoiceCommand::Last => {
                self.opened(true)?;
                self.navigate(Navigation::Last)?;
            }
            ChoiceCommand::Commit => {
                if self.visible.try_get()?
                    && let Some(key) = self.active_key()?
                {
                    self.choose(&key)?;
                } else if self.kind == ComboboxKind::Autocomplete {
                    let text = self.search.source.try_with(|value| {
                        validate_search(value)?;
                        Ok::<_, glory::ui::Error>(value.clone())
                    })??;
                    self.committed.emit(self.owner, text);
                    self.opened(false)?;
                }
            }
            ChoiceCommand::Close => {}
            ChoiceCommand::RemoveLast => {
                if self.multiple.is_none() {
                    return Err(invalid("remove-last requires multiple selection"));
                }
                // The host's empty editor observation can predate another
                // controlled edit in this tick. Recheck the accepted source.
                if self.search.source.try_with(|value| {
                    validate_search(value)?;
                    Ok::<_, glory::ui::Error>(value.is_empty())
                })?? && let Some(last) = self.values()?.last()
                {
                    self.remove(last)?;
                }
            }
        }
        Ok(())
    }
}

impl Widget for Combobox {
    fn build(&mut self, scope: &Scope) -> Result {
        let placeholder = crate::text_input::placeholder(scope, self.placeholder.take(), false)?;
        if self.disclosure_label.trim().is_empty()
            || self.disclosure_label.len() > 256
            || self.disclosure_label.contains(['\0', '\r', '\n'])
        {
            return Err(invalid(
                "multiple disclosure requires a bounded accessible label",
            ));
        }
        if self.count > 1024
            || self.option_content.len() > MAX_CUSTOM_OPTION_ROWS
            || self.visible_limit > 1024
            || self.max_values > MAX_MULTI_SELECT_VALUES
            || (self.clearable
                && (self.clear_label.trim().is_empty()
                    || self.clear_label.len() > 256
                    || self.clear_label.contains(['\0', '\r', '\n'])))
            || self.entries.len() > 1056
            || self.empty.len() > 256
            || self.empty.contains(['\0', '\r'])
        {
            return Err(invalid("combobox configuration exceeds its finite budget"));
        }
        let trigger_id = self
            .field
            .as_ref()
            .map(|field| Ok(field.id.clone()))
            .unwrap_or_else(|| composite::id("combobox", &self.key, "input", "root"))?;
        let panel_id = composite::id("combobox", &self.key, "listbox", "root")?;
        let proxy_id = composite::id("combobox", &self.key, "proxy", "root")?;
        let entries = std::mem::take(&mut self.entries)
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
            .collect::<Result<Vec<_>>>()?;
        let config = Rc::new(SelectProps {
            entries: std::sync::Arc::new(entries),
            multiple: self.kind == ComboboxKind::Multiple,
            ..Default::default()
        });
        config.validate()?;
        if self.virtualized
            && config
                .entries
                .iter()
                .any(|e| !matches!(e, SelectEntry::Option(_)))
        {
            return Err(invalid("virtualized combobox requires ungrouped options"));
        }
        for (key, content) in &self.option_content {
            let known = config
                .options()
                .any(|(option, _)| option.key.as_str() == key);
            let valid = |text: &Option<String>| {
                text.as_ref().is_none_or(|text| {
                    !text.is_empty() && text.len() <= 256 && !text.contains(['\0', '\r', '\n'])
                })
            };
            if !known
                || !valid(&content.leading)
                || !valid(&content.description)
                || !valid(&content.trailing)
            {
                return Err(invalid(
                    "combobox content requires a known option key and bounded single-line text",
                ));
            }
        }

        let form_name = composite::form_name(scope, &self.form_name)?;
        if self.kind == ComboboxKind::Autocomplete {
            for (option, _) in config.options() {
                validate_search(&option.value)?;
            }
        }
        let value = std::mem::take(&mut self.value).mount(scope);
        let check_config = config.clone();
        let selected = composite::validated(scope, &value.source, move |value| {
            validate_value(&check_config, value)
        })?;
        let multiple = if self.kind == ComboboxKind::Multiple {
            let values = std::mem::take(&mut self.values).mount(scope);
            let check_config = config.clone();
            let maximum = self.max_values;
            let selected = composite::validated(scope, &values.source, move |values| {
                if values.len() > maximum {
                    return Err(invalid(
                        "multiple selection exceeds configured selection limit",
                    ));
                }
                validate_values(&check_config, values)
            })?;
            let selected_set = scope
                .bond(move || selected.with(|values| Rc::new(values.iter().cloned().collect())));
            Some(Multiple {
                values,
                selected,
                selected_set,
                changed: Callback::new(self.values_changed.take()),
                proposing: Cell::new(false),
                maximum,
                hide_picked: self.hide_picked_options,
            })
        } else {
            None
        };
        if !self.explicit_search {
            self.search.default = selected
                .get()
                .as_ref()
                .and_then(|key| {
                    config
                        .options()
                        .find(|(option, _)| option.key.as_str() == key)
                        .map(|(option, _)| {
                            if self.kind == ComboboxKind::Autocomplete {
                                option.value.clone()
                            } else {
                                option.label.clone()
                            }
                        })
                })
                .unwrap_or_default();
        }
        let search = std::mem::take(&mut self.search).mount(scope);
        let accepted_search =
            composite::validated(scope, &search.source, |value| validate_search(value))?;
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
        let visible_open = open.source.clone();
        let visible_enabled = enabled.clone();
        let visible: Vary<bool> = scope
            .bond(move || visible_open.get() && visible_enabled.get())
            .into();
        let editable_enabled = enabled.clone();
        let editable_meta = metadata.clone();
        let editable: Vary<bool> = scope
            .bond(move || {
                editable_enabled.get() && !editable_meta.get().is_some_and(|value| value.readonly)
            })
            .into();
        let collection = Collection::new(scope, CollectionLimits::default())?;
        let cursor = RovingFocus::new(scope, collection.clone(), true)?;
        let active_slots = HighlightSlots::new(&collection);
        let window_members = self
            .virtualized
            .then(|| Rc::new(std::cell::RefCell::new(HashMap::new())));
        let query = scope.cage(query_for(
            &config,
            &accepted_search.get(),
            selected.get().as_deref(),
            self.kind,
        ));
        let options = config.clone();
        let filter = self.filter;
        let declarations: HashMap<_, _> = config
            .options()
            .enumerate()
            .map(|(i, (option, _))| (option.key.as_str().to_owned(), i))
            .collect();
        let folded: Rc<[std::cell::OnceCell<FilterLabel>]> = config
            .options()
            .map(|_| std::cell::OnceCell::new())
            .collect();
        let labels = folded.clone();
        let limit = self.visible_limit;
        let picked = multiple
            .as_ref()
            .filter(|m| m.hide_picked)
            .map(|m| m.selected_set);
        let matches = scope.bond(move || {
            let query = query.get();
            let picked = picked.map(|set| set.get());
            let mut matches = Matches::default();
            for (index, (option, _)) in options.options().enumerate() {
                if matches.rows.len() == limit {
                    break;
                }
                if !picked
                    .as_ref()
                    .is_some_and(|set| set.contains(option.key.as_str()))
                    && (query.is_empty()
                        || filter.matches(
                            labels[index].get_or_init(|| FilterLabel::new(&option.label)),
                            &query,
                        ))
                {
                    matches.rows.push(index);
                }
            }
            matches
        });
        let window = self.virtualized.then(|| OptionWindow {
            active: scope.cage(None),
            viewport: scope.cage((0., 288.)),
            row_height: self
                .common
                .theme
                .tokens
                .control(self.common.size)
                .min_height
                .max(24.),
        });
        let state = Rc::new(State {
            scope: scope.downgrade(),
            disclosure_focus: std::cell::Cell::new(false),
            kind: self.kind,
            owner: scope.id(),
            value,
            selected,
            multiple,
            search,
            accepted_search,
            query,
            composing: scope.cage(false),
            dirty: Dirty::new(scope),
            open,
            visible: visible.clone(),
            editable,
            collection,
            cursor,
            active_slots,
            window_members,
            config: config.clone(),
            folded,
            declarations,
            filter: self.filter,
            changed: Callback::new(self.changed.take()),
            searched: Callback::new(self.searched.take()),
            committed: Callback::new(self.committed.take()),
            opened: Callback::new(self.opened.take()),
            activated: Observers::new(
                self.common
                    .handlers
                    .remove(&EventKind::Activate)
                    .unwrap_or_default(),
            ),
            matches,
            window,
            select_first_on_change: self.select_first_on_change,
            auto_select_on_blur: self.auto_select_on_blur,
        });
        let cleanup = state.clone();
        scope.on_cleanup(move || {
            cleanup.changed.clear();
            if let Some(multiple) = &cleanup.multiple {
                multiple.changed.clear();
            }
            cleanup.searched.clear();
            cleanup.committed.clear();
            cleanup.opened.clear();
            cleanup.activated.clear();
        })?;
        let reference = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let input_id = trigger_id.clone();
        let input_panel = panel_id.clone();
        let input_state = state.clone();
        let panel_metadata = metadata.clone();
        let panel_accessible_name = self.common.name.clone();
        let panel_named = panel_accessible_name.is_some();
        let key = self.key.clone();
        let loading = self.loading.clone();
        let loading_meta = loading.clone();
        let input_meta = scope.bond(move || {
            let mut value = metadata.get().map(|value| *value).unwrap_or_default();
            value.placeholder = placeholder.map(|placeholder| placeholder.get());
            value.id = Some(input_id.clone());
            if input_state.kind == ComboboxKind::Autocomplete {
                if let Some(name) = form_name {
                    value.form_control = Some(FormControl {
                        name: name.get(),
                        value: None,
                    });
                }
            } else {
                value.form_control = None;
            }
            value.combobox = Some(input_state.kind);
            value.controls = Some(input_panel.clone());
            value.popup = Some(PopupKind::Listbox);
            value.expanded = Some(input_state.visible.get());
            value.busy = Some(loading_meta.get());
            value.active_descendant = if input_state.visible.get() {
                input_state
                    .current()
                    .ok()
                    .flatten()
                    .and_then(|item| composite::id("combobox", &key, "option", &item.key).ok())
            } else {
                None
            };
            Some(Box::new(value))
        });
        let clearable_editor = self.clearable
            && matches!(
                self.kind,
                ComboboxKind::Multiple | ComboboxKind::Autocomplete
            );
        let shows_loading = loading.is_reactive() || loading.get();
        let mut base = self.common.theme.control(self.common.size);
        base.apply_patch(StylePatch::Width(Some(Length::Percent(100.))));
        if clearable_editor || shows_loading {
            base.apply_patch(StylePatch::Width(Some(Length::Percent(100.))));
            let mut padding = base.get_padding().unwrap_or_else(|| Edges::all(0.));
            if shows_loading && self.loading_left {
                padding.left = padding.left.max(38.);
            }
            if clearable_editor || (shows_loading && !self.loading_left) {
                padding.right = padding.right.max(if clearable_editor && shows_loading {
                    64.
                } else {
                    38.
                });
            }
            base.apply_patch(StylePatch::Padding(Some(padding)));
        }

        let frame = (self.kind == ComboboxKind::Multiple).then(|| {
            crate::tag::editor_frame(
                scope,
                &self.common,
                enabled.clone(),
                panel_metadata.clone(),
                crate::tag::EditorActions {
                    wrapped: true,
                    leading: shows_loading && self.loading_left,
                    trailing: 1 + (clearable_editor && shows_loading && !self.loading_left) as u8,
                },
            )
        });
        if let Some(frame) = &frame {
            self.common.style = frame.input.clone();
        }
        let focused = frame.as_ref().map(|frame| frame.focused);
        let mut input = configure!(
            self.common,
            glory::ui::input(),
            scope,
            "sapid-combobox",
            base
        )
        .value(accepted_search.get())
        .enabled(enabled.clone())
        .semantics(input_meta)
        .node_ref(reference);
        for kind in [EventKind::ValueChanged, EventKind::Commit] {
            let controller = state.clone();
            let weak = scope.downgrade();
            let observers = Observers::new(self.common.handlers.remove(&kind).unwrap_or_default());
            input = input.on(kind, move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = match &event {
                    Event::ValueChanged {
                        value, composing, ..
                    } => controller.edit(value.clone(), *composing, false),
                    Event::Commit { value, .. } => controller.edit(value.clone(), false, true),
                    _ => Ok(()),
                };
                if let Err(error) = result {
                    scope.report_error(error);
                    return;
                }
                observers.emit(scope.id(), event);
            });
        }
        let controller = state.clone();
        let weak = scope.downgrade();
        let composition_observers = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Composition)
                .unwrap_or_default(),
        );
        input = input.on(EventKind::Composition, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Event::Composition { active } = &event {
                let result = (|| -> Result {
                    controller.composing.try_revise(|value| *value = *active)?;
                    if !active {
                        controller.dirty.touch()?;
                        controller.finalize_search(true)?;
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                    return;
                }
            }
            composition_observers.emit(scope.id(), event);
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let choice_observers = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Choice)
                .unwrap_or_default(),
        );
        input = input.on(EventKind::Choice, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let Event::Choice { command, .. } = &event
                && let Err(error) = controller.command(*command)
            {
                scope.report_error(error);
                return;
            }
            choice_observers.emit(scope.id(), event);
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        let focus_observers = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::FocusChanged)
                .unwrap_or_default(),
        );
        input = input.on(EventKind::FocusChanged, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            if let (Some(focused), Event::FocusChanged(value)) = (focused, &event) {
                focused.revise(|old| *old = *value);
            }
            let result = match event {
                Event::FocusChanged(false) => {
                    controller.disclosure_focus.set(false);
                    controller.blur()
                }
                Event::FocusChanged(true) if controller.editable.try_get().unwrap_or(false) => {
                    if controller.disclosure_focus.replace(false) {
                        Ok(())
                    } else {
                        controller
                            .opened(true)
                            .and_then(|()| controller.initial_cursor())
                    }
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                scope.report_error(error);
                return;
            }
            focus_observers.emit(scope.id(), event);
        });
        for (kind, handlers) in std::mem::take(&mut self.common.handlers) {
            let observers = Observers::new(handlers);
            let owner = scope.id();
            input = input.on(kind, move |event| observers.emit(owner, event));
        }
        let root = scope.create(glory::render::Descriptor::new(Props::Group))?;
        let outer = scope.child_in(root)?;
        let frame_id = composite::id("combobox", &self.key, "frame", "root")?;
        let content = if let Some(frame) = &frame {
            let content = frame.mount(
                &outer,
                frame_id.clone(),
                "sapid-multi-select-shell sapid-multi-select-values",
            )?;
            scope.retain(outer)?;
            content
        } else {
            outer
        };
        if let Some(multiple) = &state.multiple {
            let controller = state.clone();
            let theme = self.common.theme.clone();
            let plain = self.common.unstyled;
            let size = self.common.size;
            let values_root = content.create(glory::render::Descriptor::new(Props::Group))?;
            let values_scope = content.child_in(values_root)?;
            glory::ui::each(multiple.selected)
                .key(|key| key.clone())
                .children(move |entry| {
                    let key = entry.value;
                    let controller = controller.clone();
                    let theme = theme.clone();
                    glory::ui::widget(move |scope| {
                        let key = key.get();
                        let label = controller
                            .config
                            .options()
                            .find(|(option, _)| option.key.as_str() == key)
                            .map(|(option, _)| option.label.clone())
                            .ok_or_else(|| invalid("retired multiple option"))?;
                        let mut style = Style::new()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Row);
                        if !plain {
                            style = crate::tag::style(&theme, size, false);
                        }
                        let command = controller.clone();
                        let weak = scope.downgrade();
                        let mut remove = crate::close_button()
                            .theme(theme.clone())
                            .size(size)
                            .style(if plain {
                                Style::new()
                            } else {
                                crate::tag::remove_style(size)
                            })
                            .class("sapid-tag-remove")
                            .name(format!("Remove {label}"))
                            .enabled(controller.editable.clone())
                            .on(EventKind::Activate, move |_| {
                                if let Some(scope) = weak.upgrade() {
                                    let result = command.remove(&key).and_then(|()| {
                                        command.focus_editor(reference.try_get()?)?;
                                        Ok(())
                                    });
                                    if let Err(error) = result {
                                        scope.report_error(error);
                                    }
                                }
                            });
                        if plain {
                            remove = remove.unstyled();
                        }
                        glory::ui::view()
                            .class(format!(
                                "sapid-multi-select-tag {} {}{}",
                                theme.class(),
                                size.class(),
                                if plain { " sapid-unstyled" } else { "" }
                            ))
                            .style(style)
                            .fill(
                                glory::ui::text()
                                    .class("sapid-tag-label")
                                    .style(crate::tag::label_style())
                                    .content(label),
                            )
                            .fill(remove)
                            .show_in(scope)
                    })
                })
                .show_in(&values_scope)?;
            content.retain(values_scope)?;
        }
        if clearable_editor || shows_loading || self.kind == ComboboxKind::Multiple {
            let row_ref = scope.cage(None);
            glory::ui::view()
                .class("sapid-combobox-editor")
                .style(if frame.is_some() {
                    Style::new()
                        .position(glory::style::Position::Relative)
                        .display(Display::Flex)
                        .width(Length::Px(72.))
                        .min_width(Length::Px(72.))
                        .grow(1.)
                        .shrink(1.)
                } else {
                    Style::new()
                        .position(glory::style::Position::Relative)
                        .display(Display::Flex)
                        .width(Length::Percent(100.))
                        .min_width(Length::Px(0.))
                })
                .node_ref(row_ref)
                .show_in(&content)?;
            let row = scope.child_in(row_ref.get().ok_or(glory::ui::Error::Gone)?)?;
            if shows_loading && self.loading_left {
                crate::loader()
                    .theme(self.common.theme.clone())
                    .size(self.common.size)
                    .diameter(16.)
                    .decorative()
                    .visible(loading.clone())
                    .class("sapid-combobox-loading sapid-autocomplete-loading is-left")
                    .style(
                        Style::new()
                            .position(glory::style::Position::Absolute)
                            .left(Length::Px(9.))
                            .top(Length::Percent(50.))
                            .margin(Edges {
                                top: -8.,
                                ..Edges::all(0.)
                            }),
                    )
                    .show_in(&row)?;
            }
            input.show_in(&row)?;
            let has_clear = clearable_editor;
            let controller = state.clone();
            let shown = scope.bond(move || {
                controller.editable.get()
                    && !controller.composing.get()
                    && has_clear
                    && if let Some(multiple) = &controller.multiple {
                        !multiple.selected.with(Vec::is_empty)
                    } else {
                        !controller.accepted_search.with(String::is_empty)
                    }
            });
            let controller = state.clone();
            let theme = self.common.theme.clone();
            let size = self.common.size;
            let plain = self.common.unstyled;
            let label = self.clear_label.clone();
            glory::ui::when(shown, move || {
                let controller = controller.clone();
                let theme = theme.clone();
                let label = label.clone();
                glory::ui::widget(move |scope| {
                    let command = controller.clone();
                    let weak = scope.downgrade();
                    let mut button = crate::close_button()
                        .theme(theme.clone())
                        .size(size)
                        .class(if controller.multiple.is_some() {
                            "sapid-multi-select-clear"
                        } else {
                            "sapid-autocomplete-clear"
                        })
                        .name(label.clone())
                        .style(
                            Style::new()
                                .position(glory::style::Position::Absolute)
                                .right(Length::Px(7.))
                                .top(Length::Percent(50.))
                                .margin(Edges {
                                    top: -12.,
                                    ..Edges::all(0.)
                                })
                                .width(Length::Px(24.))
                                .min_width(Length::Px(24.))
                                .height(Length::Px(24.))
                                .min_height(Length::Px(24.)),
                        )
                        .on_press(move || {
                            let Some(scope) = weak.upgrade() else { return };
                            let result = (|| -> Result {
                                // Another event in this host tick may have changed
                                // policy before the clear button's DOM catches up.
                                if !command.owner.is_alive()
                                    || !command.editable.try_get()?
                                    || command.composing.try_get()?
                                {
                                    return Ok(());
                                }
                                if command.multiple.is_some() {
                                    command.select_all(true)?;
                                } else {
                                    command.clear_autocomplete()?;
                                }
                                if command.owner.is_alive() {
                                    command.focus_editor(reference.try_get()?)?;
                                }
                                Ok(())
                            })();
                            if let Err(error) = result {
                                scope.report_error(error);
                            }
                        });
                    if plain {
                        button = button.unstyled();
                    }
                    button.show_in(scope)
                })
            })
            .show_in(&row)?;
            if shows_loading && !self.loading_left {
                crate::loader()
                    .theme(self.common.theme.clone())
                    .size(self.common.size)
                    .diameter(16.)
                    .decorative()
                    .visible(loading)
                    .class("sapid-combobox-loading sapid-autocomplete-loading is-right")
                    .style(
                        Style::new()
                            .position(glory::style::Position::Absolute)
                            .right(Length::Px(if clearable_editor { 37. } else { 9. }))
                            .top(Length::Percent(50.))
                            .margin(Edges {
                                top: -8.,
                                ..Edges::all(0.)
                            }),
                    )
                    .show_in(&row)?;
            }
            if self.kind == ComboboxKind::Multiple {
                let controller = state.clone();
                let metadata_state = state.clone();
                let visibility_state = state.clone();
                let loading = self.loading.clone();
                let hides_for_loading = !self.loading_left;
                let can_clear = self.clearable;
                let owner_id = panel_id.clone();
                let weak = scope.downgrade();
                glory::ui::button()
                    .label("")
                    .name(self.disclosure_label.clone())
                    .focus(FocusMode::Programmatic)
                    .class("sapid-multi-select-disclosure")
                    .enabled(state.editable.clone())
                    .semantics(scope.bond(move || {
                        Some(Box::new(Semantics {
                            controls: Some(owner_id.clone()),
                            expanded: Some(metadata_state.visible.get()),
                            ..Default::default()
                        }))
                    }))
                    .fill(crate::input_actions::glyph(
                        crate::Icon::ChevronDown,
                        self.common.theme.muted,
                    ))
                    .style(scope.bond(move || {
                        let clear_visible = can_clear
                            && visibility_state.editable.get()
                            && !visibility_state.composing.get()
                            && visibility_state
                                .multiple
                                .as_ref()
                                .is_some_and(|m| !m.selected.with(Vec::is_empty));
                        Style::new()
                            .display(if clear_visible || (hides_for_loading && loading.get()) {
                                Display::None
                            } else {
                                Display::InlineFlex
                            })
                            .position(glory::style::Position::Absolute)
                            .right(Length::Px(7.))
                            .top(Length::Percent(50.))
                            .margin(Edges {
                                top: -12.,
                                ..Edges::all(0.)
                            })
                            .width(Length::Px(24.))
                            .min_width(Length::Px(24.))
                            .height(Length::Px(24.))
                            .min_height(Length::Px(24.))
                            .padding(Edges::all(0.))
                            .border_width(Edges::all(0.))
                            .background(Color(0, 0, 0, 0))
                            .align(Align::Center)
                            .justify(glory::style::Justify::Center)
                    }))
                    .on(EventKind::Activate, move |_| {
                        let Some(scope) = weak.upgrade() else { return };
                        let result = (|| -> Result {
                            if !controller.owner.is_alive()
                                || !controller.editable.try_get()?
                                || controller.composing.try_get()?
                            {
                                return Ok(());
                            }
                            controller.opened(true)?;
                            if controller.owner.is_alive() {
                                controller.initial_cursor()?;
                                controller.disclosure_focus.set(true);
                                controller.focus_editor(reference.try_get()?)?;
                            }
                            Ok(())
                        })();
                        if let Err(error) = result {
                            scope.report_error(error);
                        }
                    })
                    .show_in(&row)?;
            }
            content.retain(row)?;
        } else {
            input.show_in(&content)?;
        }
        let input_node = reference.get().ok_or(glory::ui::Error::Gone)?;
        let panel_label = trigger_id.clone();
        let panel_name = panel_id.clone();
        let panel_visible = visible.clone();
        let panel_multiple = self.kind == ComboboxKind::Multiple;
        let panel_anchor = if panel_multiple {
            frame_id
        } else {
            trigger_id.clone()
        };
        let floating = !self.inline_list;
        let panel_meta = scope.bond(move || {
            Some(Box::new(Semantics {
                id: Some(panel_name.clone()),
                labelled_by: if panel_named {
                    None
                } else {
                    panel_metadata
                        .get()
                        .and_then(|metadata| metadata.labelled_by)
                        .or_else(|| Some(panel_label.clone()))
                },
                navigation: Some(Orientation::Vertical),
                listbox_multiple: panel_multiple,
                hidden: !panel_visible.get(),
                layer: floating.then(|| Layer {
                    modal: false,
                    focus: LayerFocus::Preserve,
                    placement: LayerPlacement::Anchor(glory::render::AnchorPlacement {
                        match_width: true,
                        ..glory::render::AnchorPlacement::new(
                            glory::render::AnchorSide::Bottom,
                            glory::render::AnchorAlign::Start,
                        )
                    }),
                    anchor: Some(panel_anchor.clone()),
                    initial_focus: None,
                    return_focus: None,
                    ..Default::default()
                }),
                ..Default::default()
            }))
        });
        let mut panel_style = Style::new()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_width(Length::Px(0.0))
            .max_height(Limit::Px(288.0))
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
        let panel_ref = scope.cage(None);
        let controller = state.clone();
        let weak = scope.downgrade();
        let mut panel = glory::ui::view()
            .role(Role::Listbox)
            .semantics(panel_meta)
            .node_ref(panel_ref)
            .class(format!(
                "sapid-combobox-listbox {}",
                self.common.theme.class()
            ))
            .style(panel_style)
            .on(EventKind::Dismiss, move |_| {
                if let Some(scope) = weak.upgrade()
                    && let Err(error) = controller.opened(false)
                {
                    scope.report_error(error);
                }
            });
        let check_position = self.check_position;
        let aligned_labels = self.aligned_labels;
        if let Some(window) = window {
            panel = panel.on(EventKind::Scroll, move |event| {
                if let Event::Scroll { y, viewport, .. } = event {
                    let bounds = (y.max(0.), viewport.height.clamp(0., 288.));
                    if window.viewport.get_untracked() != bounds {
                        window.viewport.revise(|value| *value = bounds);
                    }
                }
            });
        }
        if let Some(name) = panel_accessible_name {
            panel = panel.name(name);
        }
        if let Some(header) = self.header.take() {
            panel = panel.fill(
                glory::ui::text()
                    .class("sapid-combobox-header")
                    .content(header),
            );
        }
        panel.show_in(&content)?;
        let items_scope = scope.child_in(panel_ref.get().ok_or(glory::ui::Error::Gone)?)?;
        if let Some(window) = window {
            let controller = state.clone();
            let rows = scope.bond(move || {
                controller.matches.with(|m| {
                    let (top, height) = window.viewport.get();
                    let end = m.rows.len();
                    let top = top.min((end as f64 * window.row_height - height).max(0.));
                    let start = ((top / window.row_height) as usize)
                        .saturating_sub(2)
                        .min(end);
                    let stop = (((top + height) / window.row_height).ceil() as usize)
                        .saturating_add(2)
                        .min(end);
                    let mut rows = m.rows[start..stop].to_vec();
                    if let Some(i) = window.active.with(|active| {
                        active
                            .as_ref()
                            .and_then(|key| m.position(&controller.declarations, key))
                    }) && !(start..stop).contains(&i)
                    {
                        rows.push(m.rows[i]);
                        rows.sort_unstable();
                    }
                    rows
                })
            });
            let controller = state.clone();
            let key = self.key.clone();
            let owner = panel_id.clone();
            let common = Rc::new(Common {
                theme: self.common.theme.clone(),
                size: self.common.size,
                unstyled: self.common.unstyled,
                ..Common::default()
            });
            let content = Rc::new(std::mem::take(&mut self.option_content));
            let dimensions = state.matches;
            glory::ui::view()
                .style(scope.bond(move || {
                    Style::new()
                        .shrink(0.)
                        .position(glory::style::Position::Relative)
                        .height(Length::Px(
                            dimensions.with(|m| m.rows.len()) as f64 * window.row_height,
                        ))
                }))
                .fill(glory::ui::each(rows).key(|&row| row).seed(move |row| {
                    let controller = controller.clone();
                    let key = key.clone();
                    let owner = owner.clone();
                    let common = common.clone();
                    let content = content.clone();
                    glory::ui::widget(move |scope| {
                        let option = controller.flat_option(row);
                        mount_option(
                            scope,
                            &controller,
                            option,
                            false,
                            OptionPresentation {
                                check_position,
                                aligned_labels,
                                key: &key,
                                owner: &owner,
                                common: &common,
                                content: content.get(option.key.as_str()),
                            },
                        )
                    })
                }))
                .show_in(&items_scope)?;
        } else {
            for (entry_index, entry) in config.entries.iter().enumerate() {
                match entry {
                    SelectEntry::Option(option) => mount_option(
                        &items_scope,
                        &state,
                        option,
                        false,
                        OptionPresentation {
                            check_position,
                            aligned_labels,
                            key: &self.key,
                            owner: &panel_id,
                            common: &self.common,
                            content: self.option_content.get(option.key.as_str()),
                        },
                    )?,
                    entry => {
                        let SelectEntry::Group(group) = entry else {
                            continue;
                        };
                        let reference = scope.cage(None);
                        let group_state = state.clone();
                        let group_config = config.clone();
                        let empty_group =
                            group.options.is_empty() && self.empty_group_message.is_some();
                        glory::ui::view()
                            .role(Role::Group)
                            .name(group.label.clone())
                            .style(
                                Style::new()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column),
                            )
                            .semantics(scope.bond(move || {
                                Some(Box::new(Semantics {
                                    hidden: !empty_group
                                        && !{
                                            match &group_config.entries[entry_index] {
                                                SelectEntry::Group(group) => {
                                                    group.options.iter().any(|option| {
                                                        group_state
                                                            .option_visible(option.key.as_str())
                                                    })
                                                }
                                                _ => {
                                                    unreachable!("static group declaration")
                                                }
                                            }
                                        },
                                    ..Default::default()
                                }))
                            }))
                            .node_ref(reference)
                            .fill(glory::ui::text().content(group.label.clone()))
                            .show_in(&items_scope)?;
                        let group_scope =
                            scope.child_in(reference.get().ok_or(glory::ui::Error::Gone)?)?;
                        if empty_group {
                            glory::ui::text()
                                .class("sapid-combobox-empty")
                                .content(self.empty_group_message.clone().unwrap_or_default())
                                .show_in(&group_scope)?;
                        }
                        for option in &group.options {
                            mount_option(
                                &group_scope,
                                &state,
                                option,
                                group.disabled,
                                OptionPresentation {
                                    check_position,
                                    aligned_labels,
                                    key: &self.key,
                                    owner: &panel_id,
                                    common: &self.common,
                                    content: self.option_content.get(option.key.as_str()),
                                },
                            )?;
                        }
                        items_scope.retain(group_scope)?;
                    }
                }
            }
        }
        let controller = state.clone();
        glory::ui::view()
            .class("sapid-combobox-empty")
            .fill(glory::ui::text().content(self.empty.clone()))
            .semantics(scope.bond(move || {
                Some(Box::new(Semantics {
                    hidden: { controller.matches.with(|m| !m.rows.is_empty()) },
                    ..Default::default()
                }))
            }))
            .show_in(&items_scope)?;
        if let Some(footer) = self.footer.take() {
            glory::ui::text()
                .class("sapid-combobox-footer")
                .content(footer)
                .show_in(&items_scope)?;
        }
        content.retain(items_scope)?;
        if let Some(window) = window {
            let slots = state.active_slots.clone();
            let visible = state.visible.clone();
            let members = state.window_members.clone();
            scope.structural(move || {
                let next = if visible.get() {
                    window.active.get().and_then(|key| {
                        members
                            .as_ref()
                            .and_then(|map| map.borrow().get(&key).cloned())
                    })
                } else {
                    None
                };
                slots.set_active(next);
            });
        } else {
            state
                .active_slots
                .bind_cursor(scope, state.cursor.clone(), state.visible.clone());
        }
        if self.kind != ComboboxKind::Autocomplete
            && (window.is_none() || form_name.is_some() || self.field.is_some())
        {
            let hidden = scope.cage(None);
            glory::ui::view()
                .semantics(Some(Box::new(Semantics {
                    hidden: true,
                    ..Default::default()
                })))
                .node_ref(hidden)
                .show_in(&content)?;
            let proxy_scope = scope.child_in(hidden.get().ok_or(glory::ui::Error::Gone)?)?;
            let form_meta = crate::field::control_metadata(
                scope,
                self.field.as_ref(),
                false,
                false.into(),
                false.into(),
                false.into(),
            );
            let proxy_meta = scope.bond(move || {
                let field_name = form_meta
                    .get()
                    .and_then(|value| value.form_control.map(|value| value.name));
                Some(Box::new(Semantics {
                    id: Some(proxy_id.clone()),
                    form_control: form_name
                        .as_ref()
                        .map(|name| name.get())
                        .or(field_name)
                        .map(|name| FormControl { name, value: None }),
                    ..Default::default()
                }))
            });
            let proxy_multiple = state
                .multiple
                .as_ref()
                .map(|multiple| multiple.selected_set);
            let declared = config.clone();
            let selection = scope.bond(move || {
                if let Some(selected) = proxy_multiple {
                    selected.with(|keys| {
                        declared
                            .options()
                            .filter(|(option, _)| keys.contains(option.key.as_str()))
                            .map(|(option, _)| option.key.clone())
                            .collect::<Vec<_>>()
                    })
                } else {
                    selected.with(|key| {
                        key.as_ref()
                            .map(|key| SemanticId::new(key.clone()).expect("validated option key"))
                            .into_iter()
                            .collect()
                    })
                }
            });
            glory::ui::select()
                .configuration((*config).clone())
                .selected(selection)
                .enabled(enabled)
                .semantics(proxy_meta)
                .show_in(&proxy_scope)?;
            content.retain(proxy_scope)?;
        }

        let controller = state.clone();
        let weak = scope.downgrade();
        let mut previous = accepted_search.get();
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let dirty = controller.dirty.take();
                let value = controller.accepted_search.try_get()?;
                if !controller.composing.try_get()? && (dirty || value != previous) {
                    scope.set_input_value(input_node, value.clone())?;
                    previous = value;
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        let controller = state.clone();
        let weak = scope.downgrade();
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let search = controller.accepted_search.try_get()?;
                let selected = controller.selected.try_get()?;
                if let Some(multiple) = &controller.multiple {
                    multiple.selected.try_with(|_| ())?;
                }
                if !controller.composing.try_get()? {
                    let query = query_for(
                        &controller.config,
                        &search,
                        selected.as_deref(),
                        controller.kind,
                    );
                    if controller.query.try_with(|old| *old != query)? {
                        controller.query.try_revise(|old| *old = query)?;
                    }
                }
                if controller.visible.try_get()? {
                    controller.repair_cursor(None)?;
                } else {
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
        if self.kind == ComboboxKind::Multiple {
            Callback::new(self.ready.take())
                .emit(scope.id(), MultiSelectHandle(Rc::downgrade(&state)));
        }
        scope.retain(state)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
