//! Editable civil date drafts over one bounded actual Input.
use crate::appearance::{Common, common_methods};
use crate::composite;
use crate::date_draft::*;
use crate::draft_input::{DraftCallbacks, DraftSession, DraftSpec};
use crate::field::control_metadata;
use crate::state::Value;
use crate::{CivilDate, DateSelection, DatesProvider, FieldControl};
use glory::render::{InputEditCapture, SemanticId, Semantics};
use glory::style::{Display, FlexDirection, Style};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};
use std::rc::Rc;
type Parser = Rc<dyn Fn(&str) -> DateParse>;
/// Finite, locale-independent date spellings supported by [`DateInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateInputFormat {
    #[default]
    Iso,
    DayMonthYear,
    MonthDayYear,
}
impl DateInputFormat {
    pub fn format(self, value: CivilDate) -> String {
        match self {
            Self::Iso => value.to_string(),
            Self::DayMonthYear => {
                format!(
                    "{:02}/{:02}/{:04}",
                    value.day(),
                    value.month(),
                    value.year()
                )
            }
            Self::MonthDayYear => {
                format!(
                    "{:02}/{:02}/{:04}",
                    value.month(),
                    value.day(),
                    value.year()
                )
            }
        }
    }
    pub fn parse(self, value: &str) -> DateParse {
        if self == Self::Iso {
            return parse_iso_date_draft(value);
        }
        if value.is_empty() {
            return DateParse::Empty;
        }
        if value.len() > 10 || !value.is_ascii() {
            return DateParse::Invalid;
        }
        for (index, byte) in value.bytes().enumerate() {
            if if index == 2 || index == 5 {
                byte != b'/'
            } else {
                !byte.is_ascii_digit()
            } {
                return DateParse::Invalid;
            }
        }
        if value.len() < 10 {
            return DateParse::Incomplete;
        }
        let first = value[0..2].parse::<u8>().ok();
        let second = value[3..5].parse::<u8>().ok();
        let year = value[6..10].parse::<u16>().ok();
        let (Some(first), Some(second), Some(year)) = (first, second, year) else {
            return DateParse::Invalid;
        };
        let (month, day) = match self {
            Self::DayMonthYear => (second, first),
            Self::MonthDayYear => (first, second),
            Self::Iso => unreachable!(),
        };
        CivilDate::new(year, month, day).map_or(DateParse::Invalid, DateParse::Date)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateInputDraft {
    pub text: String,
    pub status: DateDraftStatus,
}
#[derive(Clone, PartialEq)]
struct Snapshot {
    value: Option<CivilDate>,
    provider: DatesProvider,
    enabled: bool,
    metadata: Semantics,
}
struct DateSpec {
    source: Vary<Option<CivilDate>>,
    accepted: Cage<Snapshot>,
    parser: Parser,
    format: DateInputFormat,
}
fn invalid() -> glory::ui::Error {
    glory::render::Error::InvalidProps("invalid bounded civil date input").into()
}
fn text(value: Option<CivilDate>, format: DateInputFormat) -> String {
    value.map(|v| format.format(v)).unwrap_or_default()
}
fn status(value: Option<CivilDate>) -> DateDraftStatus {
    value.map_or(DateDraftStatus::Empty, DateDraftStatus::Valid)
}
impl DraftSpec for DateSpec {
    type Value = Option<CivilDate>;
    type Status = DateDraftStatus;
    type Draft = DateInputDraft;

    const MAX_BYTES: usize = MAX_DATE_DRAFT_BYTES;
    const TOO_LONG: DateDraftStatus = DateDraftStatus::TooLong;
    const INVALID: DateDraftStatus = DateDraftStatus::Invalid;

    fn writable(&self) -> Result<bool> {
        Ok(self
            .accepted
            .try_with(|s| s.enabled && !s.metadata.readonly)?)
    }
    fn current(&self) -> Result<Option<CivilDate>> {
        let snapshot = self.accepted.try_get()?;
        let value = self.source.try_get()?;
        Ok(
            if value.is_none_or(|d| snapshot.provider.date_bounds().contains(d)) {
                value
            } else {
                snapshot.value
            },
        )
    }
    fn accepted_value(&self) -> Result<Option<CivilDate>> {
        Ok(self.accepted.try_with(|s| s.value)?)
    }
    fn format(&self, value: Option<CivilDate>) -> String {
        text(value, self.format)
    }
    fn valid_status(&self, value: Option<CivilDate>) -> DateDraftStatus {
        status(value)
    }
    fn classify(&self, value: &str) -> Result<DateDraftStatus> {
        let bounds = self.accepted.try_with(|s| s.provider.date_bounds())?;
        Ok(classify_date_draft(value, bounds, |v| (self.parser)(v)))
    }
    fn proposal(status: DateDraftStatus) -> Option<Option<CivilDate>> {
        status.proposal()
    }
    fn make_draft(text: String, status: DateDraftStatus) -> DateInputDraft {
        DateInputDraft { text, status }
    }
    fn draft_parts(draft: &DateInputDraft) -> (&str, DateDraftStatus) {
        (&draft.text, draft.status)
    }
}
/// Editable exact ISO input; a custom parser may additionally accept bounded spellings.
pub struct DateInput {
    common: Common,
    key: String,
    provider: Vary<DatesProvider>,
    value: Value<Option<CivilDate>>,
    field: Option<FieldControl>,
    form_name: Option<Vary<String>>,
    required: Vary<bool>,
    readonly: Vary<bool>,
    invalid: Vary<bool>,
    parser: Option<Parser>,
    format: DateInputFormat,
    placeholder: Option<Vary<String>>,
    picker: bool,
    picker_label: Vary<String>,
    picker_title: Vary<String>,
    picker_close: Vary<String>,
    changed: Option<Box<dyn FnMut(Option<CivilDate>)>>,
    committed: Option<Box<dyn FnMut(Option<CivilDate>)>>,
    draft_changed: Option<Box<dyn FnMut(DateInputDraft)>>,
    rejected: Option<Box<dyn FnMut(DateDraftStatus)>>,
}
pub fn date_input(key: impl Into<String>, provider: impl Into<Vary<DatesProvider>>) -> DateInput {
    DateInput {
        common: Common::default(),
        key: key.into(),
        provider: provider.into(),
        value: Value::default(),
        field: None,
        form_name: None,
        required: false.into(),
        readonly: false.into(),
        invalid: false.into(),
        parser: None,
        format: DateInputFormat::Iso,
        placeholder: None,
        picker: true,
        picker_label: "Choose date".into(),
        picker_title: "Choose date".into(),
        picker_close: "Close date input".into(),
        changed: None,
        committed: None,
        draft_changed: None,
        rejected: None,
    }
}
impl DateInput {
    common_methods!();
    pub fn value(mut self, v: impl Into<Vary<Option<CivilDate>>>) -> Self {
        self.value.source = Some(v.into());
        self
    }
    pub fn default_value(mut self, v: Option<CivilDate>) -> Self {
        self.value.default = v;
        self
    }
    pub fn field(mut self, v: FieldControl) -> Self {
        self.common.theme = v.theme.clone();
        self.common.size = v.size;
        self.common.unstyled = v.unstyled;
        self.field = Some(v);
        self
    }
    pub fn form_name(mut self, v: impl Into<Vary<String>>) -> Self {
        self.form_name = Some(v.into());
        self
    }
    pub fn required(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.required = v.into();
        self
    }
    pub fn readonly(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.readonly = v.into();
        self
    }
    pub fn invalid(mut self, v: impl Into<Vary<bool>>) -> Self {
        self.invalid = v.into();
        self
    }
    pub fn parser(mut self, v: impl Fn(&str) -> DateParse + 'static) -> Self {
        self.parser = Some(Rc::new(v));
        self
    }
    pub fn format(mut self, v: DateInputFormat) -> Self {
        self.format = v;
        self
    }
    pub fn placeholder(mut self, v: impl Into<Vary<String>>) -> Self {
        self.placeholder = Some(v.into());
        self
    }
    pub fn picker_label(mut self, v: impl Into<Vary<String>>) -> Self {
        self.picker_label = v.into();
        self
    }
    pub fn picker_title(mut self, v: impl Into<Vary<String>>) -> Self {
        self.picker_title = v.into();
        self
    }
    pub fn picker_close_label(mut self, v: impl Into<Vary<String>>) -> Self {
        self.picker_close = v.into();
        self
    }
    pub fn with_picker(mut self, v: bool) -> Self {
        self.picker = v;
        self
    }
    pub fn on_value_change(mut self, v: impl FnMut(Option<CivilDate>) + 'static) -> Self {
        self.changed = Some(Box::new(v));
        self
    }
    pub fn on_commit(mut self, v: impl FnMut(Option<CivilDate>) + 'static) -> Self {
        self.committed = Some(Box::new(v));
        self
    }
    pub fn on_draft_change(mut self, v: impl FnMut(DateInputDraft) + 'static) -> Self {
        self.draft_changed = Some(Box::new(v));
        self
    }
    pub fn on_reject(mut self, v: impl FnMut(DateDraftStatus) + 'static) -> Self {
        self.rejected = Some(Box::new(v));
        self
    }
}
impl Widget for DateInput {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.key.is_empty()
            || self.key.len() > 57
            || !self
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(invalid());
        }
        let error_id = SemanticId::new(format!("{}-date-error", self.key))?;
        let format = self.format;
        let control = std::mem::take(&mut self.value).mount(scope);
        let value = control.source.clone();
        let provider = self.provider.clone();
        let enabled = self
            .field
            .as_ref()
            .map(|f| f.enabled(scope, self.common.enabled.clone()))
            .unwrap_or_else(|| self.common.enabled.clone());
        let metadata = control_metadata(
            scope,
            self.field.as_ref(),
            self.common.name.is_some(),
            self.required.clone(),
            self.readonly.clone(),
            self.invalid.clone(),
        );
        let form_name = composite::form_name(scope, &self.form_name)?;
        let placeholder = crate::text_input::placeholder(scope, self.placeholder.take(), false)?;
        let source_value = value.clone();
        let source = scope.bond(move || {
            let mut metadata = metadata.get().map(|s| *s).unwrap_or_default();
            metadata.input_edit = Some(InputEditCapture {
                max_bytes: MAX_DATE_DRAFT_BYTES,
            });
            if let Some(name) = form_name {
                metadata.form_control = Some(glory::render::FormControl {
                    name: name.get(),
                    value: None,
                });
            }
            metadata.placeholder = placeholder.map(|value| value.get());
            Snapshot {
                value: source_value.get(),
                provider: provider.get(),
                enabled: enabled.get(),
                metadata,
            }
        });
        let accepted = composite::validated(scope, &source.into(), |s: &Snapshot| {
            if s.value.is_none_or(|d| s.provider.date_bounds().contains(d)) {
                Ok(())
            } else {
                Err(invalid())
            }
        })?;
        let (state, initial_text) = DraftSession::new(
            scope,
            control,
            DateSpec {
                source: value,
                accepted,
                parser: self
                    .parser
                    .clone()
                    .unwrap_or_else(|| Rc::new(move |value| format.parse(value))),
                format,
            },
            DraftCallbacks {
                changed: self.changed.take(),
                committed: self.committed.take(),
                draft_changed: self.draft_changed.take(),
                rejected: self.rejected.take(),
            },
        )?;
        let draft = state.draft();
        let wrapper = scope.cage(None);
        glory::ui::view()
            .class("sapid-date-input-group")
            .style(
                Style::new()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.),
            )
            .node_ref(wrapper)
            .show_in(scope)?;
        let content = scope.child_in(wrapper.get().ok_or(glory::ui::Error::Gone)?)?;
        let input_content =
            crate::input_actions::frame(&content, &self.common, "sapid-date-input-frame")?;
        let class = self.common.classes(scope, "sapid-date-input");
        let id = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let error = error_id.clone();
        let input_metadata: Vary<Option<Box<Semantics>>> = scope
            .bond(move || {
                let mut meta = accepted.with(|s| s.metadata.clone());
                if draft.with(|d| d.status.is_error()) {
                    meta.invalid = true;
                    if meta.error_message.is_none() {
                        meta.error_message = Some(error.clone());
                    }
                }
                Some(Box::new(meta))
            })
            .into();
        let style = crate::input_actions::display_style(
            scope,
            &self.common,
            accepted.map(|s| s.enabled).into(),
            input_metadata.clone(),
            usize::from(self.picker),
        );
        let mut input = glory::ui::input()
            .class(class)
            .style(style)
            .value(initial_text.clone())
            .node_ref(id)
            .focus(self.common.focus)
            .enabled(scope.bond(move || accepted.with(|s| s.enabled)))
            .semantics(input_metadata);
        if let Some(name) = self.common.name.take() {
            input = input.name(name);
        }
        let input = state.attach_input(scope, input, &mut self.common.handlers)?;
        input.show_in(&input_content)?;
        let node = id.get().ok_or(glory::ui::Error::Gone)?;
        state.bind_reconciliation(scope, node)?;
        glory::ui::view()
            .class("sapid-date-input-error")
            .semantics(scope.bond(move || {
                Some(Box::new(Semantics {
                    id: Some(error_id.clone()),
                    hidden: !draft.with(|d| d.status.is_error()),
                    ..Default::default()
                }))
            }))
            .fill(glory::ui::text().content(scope.bond(move || {
                draft
                    .with(|d| match d.status {
                        DateDraftStatus::Invalid => "Enter a valid date",
                        DateDraftStatus::OutOfBounds(_) => "Date is outside the allowed bounds",
                        DateDraftStatus::TooLong => "Date input exceeds 64 bytes",
                        _ => "",
                    })
                    .to_owned()
            })))
            .show_in(&content)?;
        if self.picker {
            let open = scope.cage(false);
            let s = state.clone();
            let theme = self.common.theme.clone();
            let size = self.common.size;
            let picker_value = state.source().clone();
            let picker_selection = scope.bond(move || DateSelection::Single(picker_value.get()));
            let calendar_key = format!("{}-days", self.key);
            let dialog_key = format!("{}-picker", self.key);
            let close = composite::id("dialog", &dialog_key, "close", "root")?;
            crate::dialog(dialog_key)
                .initial_focus(close)
                .label(self.picker_label.clone())
                .trigger_style(crate::input_actions::action_style(&self.common, 0))
                .trigger_content({
                    let color = self.common.theme.muted;
                    move || crate::input_actions::glyph(crate::Icon::Calendar, color)
                })
                .title(self.picker_title.clone())
                .close_label(self.picker_close.clone())
                .open(open)
                .on_open_change(move |v| open.revise(|old| *old = v))
                .theme(theme.clone())
                .size(size)
                .enabled(scope.bond(move || accepted.with(|s| s.enabled)))
                .content_policy(crate::ContentPolicy::KeepMounted)
                .content(move || {
                    let s = s.clone();
                    crate::date_picker(calendar_key.clone(), accepted.map(|s| s.provider))
                        .value(picker_selection)
                        .enabled(accepted.map(|s| s.enabled))
                        .readonly(accepted.map(|s| s.metadata.readonly))
                        .theme(theme.clone())
                        .size(size)
                        .on_value_change(move |v| {
                            if let DateSelection::Single(next) = v
                                && s.ensure().is_ok()
                            {
                                let result = (|| -> Result {
                                    if s.choose(next)? {
                                        open.revise(|v| *v = false);
                                    }
                                    Ok(())
                                })();
                                s.report(result);
                            }
                        })
                })
                .show_in(&input_content)?;
        }
        scope.retain(state)?;
        scope.retain(input_content)?;
        scope.retain(content)
    }
}
