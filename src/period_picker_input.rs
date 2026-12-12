//! Readonly successful text control with an independent host-owned Dialog trigger.
use crate::appearance::{Common, common_methods};
use crate::composite::{self, Callback};
use crate::picker_shell::{PickerDisplay, PickerShell};
use crate::state::Value;
use crate::{
    CivilYear, DateLocale, DatePeriod, DatePickerMode, DateSelectionError, DatesProvider,
    FieldControl, PeriodBounds, PeriodRangeSelection, PeriodSelection, YearMonth,
};
use glory::render::{Direction, NodeId};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeriodInputFormat {
    #[default]
    Iso,
    Localized,
}
impl PeriodInputFormat {
    fn format<T: DatePeriod>(self, value: PeriodSelection<T>, locale: DateLocale) -> String {
        if self == Self::Iso {
            return value.format_iso();
        }
        let period = |value: T| {
            if T::MONTH {
                locale.month_label(
                    <YearMonth as DatePeriod>::from_ordinal(value.ordinal())
                        .expect("sealed month domain"),
                )
            } else {
                let year = value.ordinal() + 1;
                match locale {
                    DateLocale::En => format!("{year:04}"),
                    DateLocale::ZhCn => format!("{year}年"),
                }
            }
        };
        match value {
            PeriodSelection::Single(value) => value.map(period).unwrap_or_default(),
            PeriodSelection::Multiple(values) => {
                values.iter().map(period).collect::<Vec<_>>().join(", ")
            }
            PeriodSelection::Range(PeriodRangeSelection::Empty) => String::new(),
            PeriodSelection::Range(PeriodRangeSelection::Start(value)) => {
                format!("{} –", period(value))
            }
            PeriodSelection::Range(PeriodRangeSelection::Complete(range)) => {
                format!("{} – {}", period(range.start()), period(range.end()))
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Snapshot<T: DatePeriod> {
    value: PeriodSelection<T>,
    provider: DatesProvider,
}
/// A display Input and a separate real Button open a modal date selection Dialog.
/// The display is readonly in every mode; `readonly(true)` also locks selection.
pub struct PeriodPickerInput<T: DatePeriod> {
    common: Common,
    shell: PickerShell,
    provider: Vary<DatesProvider>,
    mode: DatePickerMode,
    value: Value<PeriodSelection<T>>,
    default_set: bool,
    direction: Direction,
    excluded: Vec<T>,
    deselect: bool,
    year: Option<Vary<CivilYear>>,
    default_year: Option<CivilYear>,
    display_format: PeriodInputFormat,
    grid_ref: Option<Cage<Option<NodeId>>>,
    changed: Option<Box<dyn FnMut(PeriodSelection<T>)>>,
    rejected: Option<Box<dyn FnMut(DateSelectionError)>>,
    year_changed: Option<Box<dyn FnMut(CivilYear)>>,
}
pub type MonthPickerInput = PeriodPickerInput<YearMonth>;
pub type YearPickerInput = PeriodPickerInput<CivilYear>;
pub fn month_picker_input(
    key: impl Into<String>,
    provider: impl Into<Vary<DatesProvider>>,
) -> MonthPickerInput {
    period_input(key, provider)
}
pub fn year_picker_input(
    key: impl Into<String>,
    provider: impl Into<Vary<DatesProvider>>,
) -> YearPickerInput {
    period_input(key, provider)
}
fn period_input<T: DatePeriod>(
    key: impl Into<String>,
    provider: impl Into<Vary<DatesProvider>>,
) -> PeriodPickerInput<T> {
    PeriodPickerInput {
        common: Common::default(),
        shell: PickerShell::new(
            key.into(),
            if T::MONTH {
                "Choose months"
            } else {
                "Choose years"
            },
            if T::MONTH {
                "Clear months"
            } else {
                "Clear years"
            },
            "Close period picker",
        ),
        provider: provider.into(),
        mode: DatePickerMode::Single,
        value: Value::default(),
        default_set: false,
        direction: Direction::Ltr,
        excluded: Vec::new(),
        deselect: false,
        year: None,
        default_year: None,
        display_format: PeriodInputFormat::Iso,
        grid_ref: None,
        changed: None,
        rejected: None,
        year_changed: None,
    }
}
impl<T: DatePeriod> PeriodPickerInput<T> {
    common_methods!();
    pub fn display_format(mut self, value: PeriodInputFormat) -> Self {
        self.display_format = value;
        self
    }
    pub fn placeholder(mut self, value: impl Into<Vary<String>>) -> Self {
        self.shell.placeholder = value.into();
        self
    }
    pub fn clearable(mut self, value: bool) -> Self {
        self.shell.clearable = value;
        self
    }
    pub fn clear_label(mut self, value: impl Into<String>) -> Self {
        self.shell.clear_label = value.into();
        self
    }
    pub fn mode(mut self, v: DatePickerMode) -> Self {
        self.mode = v;
        self
    }
    pub fn value(mut self, v: impl Into<Vary<PeriodSelection<T>>>) -> Self {
        self.value.source = Some(v.into());
        self
    }
    pub fn default_value(mut self, v: PeriodSelection<T>) -> Self {
        self.value.default = v;
        self.default_set = true;
        self
    }
    pub fn open(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.shell.open.source = Some(v.into());
        self
    }
    pub fn default_open(mut self, v: bool) -> Self {
        self.shell.open.default = v;
        self
    }
    pub fn readonly(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.shell.readonly = v.into();
        self
    }
    pub fn required(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.shell.required = v.into();
        self
    }
    pub fn invalid(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.shell.invalid = v.into();
        self
    }
    pub fn field(mut self, v: FieldControl) -> Self {
        self.common.theme = v.theme.clone();
        self.common.size = v.size;
        self.common.unstyled = v.unstyled;
        self.shell.field = Some(v);
        self
    }
    /// Explicit ISO successful-control name, independent of the accessible name.
    pub fn form_name(mut self, v: impl Into<Vary<String>>) -> Self {
        self.shell.form_name = Some(v.into());
        self
    }
    pub fn direction(mut self, v: Direction) -> Self {
        self.direction = v;
        self
    }
    pub fn exclude_values(mut self, v: impl IntoIterator<Item = T>) -> Self {
        self.excluded = v
            .into_iter()
            .take(crate::MAX_EXCLUDED_PERIODS + 1)
            .collect();
        self
    }
    pub fn exclude_value(mut self, v: T) -> Self {
        if self.excluded.len() <= crate::MAX_EXCLUDED_PERIODS {
            self.excluded.push(v);
        }
        self
    }
    pub fn allow_deselect(mut self, v: bool) -> Self {
        self.deselect = v;
        self
    }
    pub fn year(mut self, v: impl Into<Vary<CivilYear>>) -> Self {
        self.year = Some(v.into());
        self
    }
    pub fn default_year(mut self, v: CivilYear) -> Self {
        self.default_year = Some(v);
        self
    }
    pub fn trigger_label(mut self, v: impl Into<Vary<String>>) -> Self {
        self.shell.trigger_label = v.into();
        self
    }
    pub fn title(mut self, v: impl Into<Vary<String>>) -> Self {
        self.shell.title = v.into();
        self
    }
    pub fn close_label(mut self, v: impl Into<Vary<String>>) -> Self {
        self.shell.close_label = v.into();
        self
    }
    pub fn trigger_ref(mut self, v: Cage<Option<NodeId>>) -> Self {
        self.shell.trigger_ref = Some(v);
        self
    }
    pub fn panel_ref(mut self, v: Cage<Option<NodeId>>) -> Self {
        self.shell.panel_ref = Some(v);
        self
    }
    pub fn grid_ref(mut self, v: Cage<Option<NodeId>>) -> Self {
        self.grid_ref = Some(v);
        self
    }
    pub fn on_value_change(mut self, v: impl FnMut(PeriodSelection<T>) + 'static) -> Self {
        self.changed = Some(Box::new(v));
        self
    }
    pub fn on_reject(mut self, v: impl FnMut(DateSelectionError) + 'static) -> Self {
        self.rejected = Some(Box::new(v));
        self
    }
    pub fn on_open_change(mut self, v: impl FnMut(bool) + 'static) -> Self {
        self.shell.open_changed = Some(Box::new(v));
        self
    }
    pub fn on_year_change(mut self, v: impl FnMut(CivilYear) + 'static) -> Self {
        self.year_changed = Some(Box::new(v));
        self
    }
}
impl<T: DatePeriod> Widget for PeriodPickerInput<T> {
    fn build(&mut self, scope: &Scope) -> Result {
        if !self.shell.valid() || self.excluded.len() > crate::MAX_EXCLUDED_PERIODS {
            return Err(glory::render::Error::InvalidProps(
                "invalid date picker input key or exclusions",
            )
            .into());
        }
        if self.value.source.is_none() && !self.default_set {
            self.value.default = PeriodSelection::empty(self.mode);
        }
        let value = std::mem::take(&mut self.value).mount(scope);
        let mode = self.mode;
        let source = value.source.clone();
        let provider = self.provider.clone();
        let snapshot = scope.bond(move || Snapshot {
            value: source.get(),
            provider: provider.get(),
        });
        let accepted = composite::validated(scope, &snapshot.into(), move |s: &Snapshot<T>| {
            s.value
                .validate(mode, PeriodBounds::from_dates(s.provider.date_bounds()))
                .map_err(|_| {
                    glory::render::Error::InvalidProps("invalid date picker input selection").into()
                })
        })?;
        let owner = scope.id();
        let changed = Callback::new(self.changed.take());
        let rejected = Callback::new(self.rejected.take());
        let year_changed = Callback::new(self.year_changed.take());
        let callbacks = (changed.clone(), rejected.clone(), year_changed.clone());
        scope.on_cleanup(move || {
            callbacks.0.clear();
            callbacks.1.clear();
            callbacks.2.clear();
        })?;
        let display_format = self.display_format;
        let key = format!("{}-grid", self.shell.key);
        let theme = self.common.theme.clone();
        let size = self.common.size;
        let unstyled = self.common.unstyled;
        let direction = self.direction;
        let excluded = std::mem::take(&mut self.excluded);
        let deselect = self.deselect;
        let year = self.year.take();
        let default_year = self.default_year;
        let grid_ref = self.grid_ref;
        let calendar_source = value.source.clone();
        let callback_value = value.clone();
        let clear_changed = changed.clone();
        self.shell.mount(
            scope,
            &mut self.common,
            PickerDisplay {
                text: scope.bond(move || {
                    accepted.with(|s| display_format.format(s.value, s.provider.locale_value()))
                }),
                submission: accepted.map(|s| s.value.format_iso()).into(),
                frame_class: if T::MONTH {
                    "sapid-month-picker-input"
                } else {
                    "sapid-year-picker-input"
                },
                input_class: "sapid-period-picker-display",
                clear_class: "sapid-period-picker-clear",
            },
            move || accepted.with(|s| s.value.anchor().is_some()),
            move || {
                let empty = PeriodSelection::empty(mode);
                value.accept(&empty)?;
                clear_changed.emit(owner, empty);
                Ok(())
            },
            move |active, readonly, callback_open, opened| {
                let callback_value = callback_value.clone();
                let changed = changed.clone();
                let rejected = rejected.clone();
                let year_changed = year_changed.clone();
                let mut picker = crate::period_picker::period_picker::<T>(
                    key.clone(),
                    accepted.map(|s| s.provider),
                )
                .mode(mode)
                .value(calendar_source.clone())
                .enabled(active.clone())
                .readonly(readonly.clone())
                .direction(direction)
                .allow_deselect(deselect)
                .exclude_values(excluded.iter().copied())
                .theme(theme.clone())
                .size(size)
                .on_value_change(move |next| {
                    if !owner.is_alive() {
                        return;
                    }
                    if callback_value.accept(&next).is_err() {
                        return;
                    }
                    changed.emit(owner, next);
                    if owner.is_alive()
                        && mode != DatePickerMode::Multiple
                        && next.is_complete()
                        && callback_value.source.try_get().ok() == Some(next)
                        && callback_open.accept(&false).is_ok()
                    {
                        opened.emit(owner, false);
                    }
                })
                .on_reject(move |e| rejected.emit(owner, e))
                .on_year_change(move |m| year_changed.emit(owner, m));
                if let Some(year) = &year {
                    picker = picker.year(year.clone());
                }
                if let Some(year) = default_year {
                    picker = picker.default_year(year);
                }
                if let Some(reference) = grid_ref {
                    picker = picker.node_ref(reference);
                }
                if unstyled {
                    picker = picker.unstyled();
                }
                picker
            },
        )
    }
}
