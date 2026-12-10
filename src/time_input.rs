//! Editable wall-clock drafts over one bounded actual Input.
use crate::appearance::{Common, common_methods};
use crate::composite;
use crate::draft_input::{DraftCallbacks, DraftSession, DraftSpec};
use crate::field::control_metadata;
use crate::state::Value;
use crate::time_model::*;
use crate::{FieldControl, LocalTime};
use glory::render::{InputEditCapture, SemanticId, Semantics};
use glory::style::StylePatch;
use glory::style::{Display, FlexDirection, Length, Style};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeInputDraft {
    pub text: String,
    pub status: TimeDraftStatus,
}
#[derive(Clone, PartialEq)]
struct Snapshot {
    value: Option<LocalTime>,
    bounds: TimeBounds,
    enabled: bool,
    metadata: Semantics,
}
struct TimeSpec {
    source: Vary<Option<LocalTime>>,
    accepted: Cage<Snapshot>,
    format: TimeFormat,
}
fn invalid() -> glory::ui::Error {
    glory::render::Error::InvalidProps("invalid bounded wall-clock time input").into()
}
fn text(value: Option<LocalTime>, format: TimeFormat) -> String {
    value
        .map(|v| format.format(v).expect("validated time precision"))
        .unwrap_or_default()
}
fn status(value: Option<LocalTime>) -> TimeDraftStatus {
    value.map_or(TimeDraftStatus::Empty, TimeDraftStatus::Valid)
}
impl DraftSpec for TimeSpec {
    type Value = Option<LocalTime>;
    type Status = TimeDraftStatus;
    type Draft = TimeInputDraft;

    const MAX_BYTES: usize = MAX_TIME_DRAFT_BYTES;
    const TOO_LONG: TimeDraftStatus = TimeDraftStatus::TooLong;
    const INVALID: TimeDraftStatus = TimeDraftStatus::Invalid;

    fn writable(&self) -> Result<bool> {
        Ok(self
            .accepted
            .try_with(|s| s.enabled && !s.metadata.readonly)?)
    }
    fn current(&self) -> Result<Option<LocalTime>> {
        let snapshot = self.accepted.try_get()?;
        let value = self.source.try_get()?;
        Ok(
            if value.is_none_or(|d| snapshot.bounds.contains(d) && self.format.validate(d).is_ok())
            {
                value
            } else {
                snapshot.value
            },
        )
    }
    fn accepted_value(&self) -> Result<Option<LocalTime>> {
        Ok(self.accepted.try_with(|s| s.value)?)
    }
    fn format(&self, value: Option<LocalTime>) -> String {
        text(value, self.format)
    }
    fn valid_status(&self, value: Option<LocalTime>) -> TimeDraftStatus {
        status(value)
    }
    fn classify(&self, value: &str) -> Result<TimeDraftStatus> {
        let bounds = self.accepted.try_with(|s| s.bounds)?;
        Ok(classify_time_draft(value, self.format, bounds))
    }
    fn proposal(status: TimeDraftStatus) -> Option<Option<LocalTime>> {
        status.proposal()
    }
    fn make_draft(text: String, status: TimeDraftStatus) -> TimeInputDraft {
        TimeInputDraft { text, status }
    }
    fn draft_parts(draft: &TimeInputDraft) -> (&str, TimeDraftStatus) {
        (&draft.text, draft.status)
    }
}
/// One actual editable Input with exact finite wall-clock display formatting.
pub struct TimeInput {
    common: Common,
    key: String,
    bounds: Vary<TimeBounds>,
    value: Value<Option<LocalTime>>,
    field: Option<FieldControl>,
    form_name: Option<Vary<String>>,
    placeholder: Option<Vary<String>>,
    required: Vary<bool>,
    readonly: Vary<bool>,
    invalid: Vary<bool>,
    format: TimeFormat,
    changed: Option<Box<dyn FnMut(Option<LocalTime>)>>,
    committed: Option<Box<dyn FnMut(Option<LocalTime>)>>,
    draft_changed: Option<Box<dyn FnMut(TimeInputDraft)>>,
    rejected: Option<Box<dyn FnMut(TimeDraftStatus)>>,
}
pub fn time_input(key: impl Into<String>) -> TimeInput {
    TimeInput {
        common: Common::default(),
        key: key.into(),
        bounds: TimeBounds::default().into(),
        value: Value::default(),
        field: None,
        form_name: None,
        placeholder: None,
        required: false.into(),
        readonly: false.into(),
        invalid: false.into(),
        format: TimeFormat::default(),
        changed: None,
        committed: None,
        draft_changed: None,
        rejected: None,
    }
}
impl TimeInput {
    common_methods!();
    pub fn value(mut self, v: impl Into<Vary<Option<LocalTime>>>) -> Self {
        self.value.source = Some(v.into());
        self
    }
    pub fn default_value(mut self, v: Option<LocalTime>) -> Self {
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
    pub fn placeholder(mut self, value: impl Into<Vary<String>>) -> Self {
        self.placeholder = Some(value.into());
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
    pub fn format(mut self, format: TimeFormat) -> Self {
        self.format = format;
        self
    }
    pub fn bounds(mut self, bounds: impl Into<Vary<TimeBounds>>) -> Self {
        self.bounds = bounds.into();
        self
    }
    pub fn on_value_change(mut self, v: impl FnMut(Option<LocalTime>) + 'static) -> Self {
        self.changed = Some(Box::new(v));
        self
    }
    pub fn on_commit(mut self, v: impl FnMut(Option<LocalTime>) + 'static) -> Self {
        self.committed = Some(Box::new(v));
        self
    }
    pub fn on_draft_change(mut self, v: impl FnMut(TimeInputDraft) + 'static) -> Self {
        self.draft_changed = Some(Box::new(v));
        self
    }
    pub fn on_reject(mut self, v: impl FnMut(TimeDraftStatus) + 'static) -> Self {
        self.rejected = Some(Box::new(v));
        self
    }
}
impl Widget for TimeInput {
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
        let error_id = SemanticId::new(format!("{}-time-error", self.key))?;
        let placeholder = crate::text_input::placeholder(scope, self.placeholder.take(), false)?;
        let control = std::mem::take(&mut self.value).mount(scope);
        let value = control.source.clone();
        let bounds = self.bounds.clone();
        let format = self.format;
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
        let metadata = if let Some(placeholder) = placeholder {
            scope
                .bond(move || {
                    let mut state = metadata.get().unwrap_or_default();
                    state.placeholder = Some(placeholder.get());
                    Some(state)
                })
                .into()
        } else {
            metadata
        };
        let form_name = composite::form_name(scope, &self.form_name)?;
        let source_value = value.clone();
        let source = scope.bond(move || {
            let mut metadata = metadata.get().map(|s| *s).unwrap_or_default();
            metadata.input_edit = Some(InputEditCapture {
                max_bytes: MAX_TIME_DRAFT_BYTES,
            });
            if let Some(name) = form_name {
                metadata.form_control = Some(glory::render::FormControl {
                    name: name.get(),
                    value: None,
                });
            }
            Snapshot {
                value: source_value.get(),
                bounds: bounds.get(),
                enabled: enabled.get(),
                metadata,
            }
        });
        let accepted = composite::validated(scope, &source.into(), move |s: &Snapshot| {
            if s.value
                .is_none_or(|d| s.bounds.contains(d) && format.validate(d).is_ok())
            {
                Ok(())
            } else {
                Err(invalid())
            }
        })?;
        let (state, initial_text) = DraftSession::new(
            scope,
            control,
            TimeSpec {
                source: value,
                accepted,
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
            .class("sapid-time-input-group")
            .style(
                Style::new()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.),
            )
            .node_ref(wrapper)
            .show_in(scope)?;
        let content = scope.child_in(wrapper.get().ok_or(glory::ui::Error::Gone)?)?;
        let default_height = self
            .common
            .theme
            .control(self.common.size)
            .get_min_height()
            .unwrap_or(Length::Px(36.));
        let (class, appearance) = self.common.appearance(
            scope,
            "sapid-time-input",
            self.common
                .theme
                .control(self.common.size)
                .width(Length::Px(240.)),
        );
        let style = scope.bond(move || {
            let mut style = appearance.get();
            style.apply_patch(StylePatch::Width(
                style.get_width().or(Some(Length::Px(240.))),
            ));
            style.apply_patch(StylePatch::MinHeight(
                style.get_min_height().or(Some(default_height)),
            ));
            style
        });
        let id = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let error = error_id.clone();
        let mut input = glory::ui::input()
            .class(class)
            .style(style)
            .value(initial_text.clone())
            .node_ref(id)
            .focus(self.common.focus)
            .enabled(scope.bond(move || accepted.with(|s| s.enabled)))
            .semantics(scope.bond(move || {
                let mut meta = accepted.with(|s| s.metadata.clone());
                if draft.with(|d| d.status.is_error()) {
                    meta.invalid = true;
                    if meta.error_message.is_none() {
                        meta.error_message = Some(error.clone());
                    }
                }
                Some(Box::new(meta))
            }));
        if let Some(name) = self.common.name.take() {
            input = input.name(name);
        }
        let input = state.attach_input(scope, input, &mut self.common.handlers)?;
        input.show_in(&content)?;
        let node = id.get().ok_or(glory::ui::Error::Gone)?;
        state.bind_reconciliation(scope, node)?;
        glory::ui::view()
            .class("sapid-time-input-error")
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
                        TimeDraftStatus::Invalid => "Enter a valid time",
                        TimeDraftStatus::OutOfBounds(_) => "Time is outside the allowed bounds",
                        TimeDraftStatus::TooLong => "Time input exceeds 32 bytes",
                        _ => "",
                    })
                    .to_owned()
            })))
            .show_in(&content)?;
        scope.retain(state)?;
        scope.retain(content)
    }
}
