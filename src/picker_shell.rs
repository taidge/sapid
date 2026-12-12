//! Shared readonly display, form submission and dialog for date and period pickers.
use crate::FieldControl;
use crate::appearance::Common;
use crate::composite::{self, Callback, ContentPolicy};
use crate::state::{Control, Value};
use glory::render::{FormControl, NodeId};
use glory::style::{Display, StylePatch};
use glory::ui::{Result, Widget};
use glory::{Bond, Cage, Scope, Vary};

pub(crate) struct PickerShell {
    pub key: String,
    pub open: Value<bool>,
    pub readonly: Vary<bool>,
    pub required: Vary<bool>,
    pub invalid: Vary<bool>,
    pub field: Option<FieldControl>,
    pub form_name: Option<Vary<String>>,
    pub placeholder: Vary<String>,
    pub clearable: bool,
    pub clear_label: String,
    pub trigger_label: Vary<String>,
    pub title: Vary<String>,
    pub close_label: Vary<String>,
    pub trigger_ref: Option<Cage<Option<NodeId>>>,
    pub panel_ref: Option<Cage<Option<NodeId>>>,
    pub open_changed: Option<Box<dyn FnMut(bool)>>,
}

pub(crate) struct PickerDisplay {
    pub text: Bond<String>,
    pub submission: Vary<String>,
    pub frame_class: &'static str,
    pub input_class: &'static str,
    pub clear_class: &'static str,
}

impl PickerShell {
    pub fn new(
        key: String,
        choose: &'static str,
        clear: &'static str,
        close: &'static str,
    ) -> Self {
        Self {
            key,
            open: Value::default(),
            readonly: false.into(),
            required: false.into(),
            invalid: false.into(),
            field: None,
            form_name: None,
            placeholder: choose.into(),
            clearable: false,
            clear_label: clear.into(),
            trigger_label: choose.into(),
            title: choose.into(),
            close_label: close.into(),
            trigger_ref: None,
            panel_ref: None,
            open_changed: None,
        }
    }

    // Validate before deriving the dialog and panel keys.
    pub fn valid(&self) -> bool {
        !self.key.is_empty()
            && self.key.len() <= 57
            && self
                .key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && !self.clear_label.trim().is_empty()
            && self.clear_label.len() <= 120
            && !self.clear_label.contains(['\0', '\r', '\n'])
    }

    pub fn mount<W: Widget + 'static>(
        &mut self,
        scope: &Scope,
        common: &mut Common,
        display: PickerDisplay,
        has_value: impl Fn() -> bool + Copy + 'static,
        clear: impl Fn() -> Result + 'static,
        panel: impl Fn(Vary<bool>, Vary<bool>, Control<bool>, Callback<bool>) -> W + 'static,
    ) -> Result {
        let owner = scope.id();
        let weak = scope.downgrade();
        let open = std::mem::take(&mut self.open).mount(scope);
        let opened = Callback::new(self.open_changed.take());
        let cleanup = opened.clone();
        scope.on_cleanup(move || cleanup.clear())?;
        let enabled = self
            .field
            .as_ref()
            .map(|f| f.enabled(scope, common.enabled.clone()))
            .unwrap_or_else(|| common.enabled.clone());
        let readonly = self
            .field
            .as_ref()
            .map(|f| f.readonly_state(scope, self.readonly.clone()))
            .unwrap_or_else(|| self.readonly.clone());
        let metadata = crate::field::control_metadata(
            scope,
            self.field.as_ref(),
            common.name.is_some(),
            self.required.clone(),
            true.into(),
            self.invalid.clone(),
        );
        let form_name = composite::form_name(scope, &self.form_name)?;
        let placeholder = composite::validated(scope, &self.placeholder, |value| {
            if value.len() <= 240 && !value.contains(['\0', '\r', '\n']) {
                Ok(())
            } else {
                Err(glory::render::Error::InvalidProps("invalid picker placeholder").into())
            }
        })?;
        let metadata = scope.bond(move || {
            let mut s = metadata.get().unwrap_or_default();
            s.placeholder = Some(placeholder.get());
            if let Some(name) = form_name {
                s.form_control = Some(FormControl {
                    name: name.get(),
                    value: None,
                });
            }
            Some(s)
        });
        let content = crate::input_actions::frame(scope, common, display.frame_class)?;
        let classes = common.classes(scope, display.input_class);
        let style = crate::input_actions::display_style(
            scope,
            common,
            enabled.clone(),
            metadata.into(),
            if self.clearable { 2 } else { 1 },
        );
        let display_ref = common.node_ref.unwrap_or_else(|| scope.cage(None));
        let mut input = glory::ui::input()
            .class(classes)
            .style(style)
            .enabled(enabled.clone())
            .focus(common.focus)
            .node_ref(display_ref)
            .value(display.text)
            .semantics(crate::input_actions::display_metadata(
                scope,
                metadata.into(),
            ));
        if let Some(name) = common.name.take() {
            input = input.name(name);
        }
        for (kind, mut callbacks) in std::mem::take(&mut common.handlers) {
            input = input.on(kind, move |e| {
                crate::appearance::observe(&mut callbacks, owner, e)
            });
        }
        input.show_in(&content)?;
        crate::input_actions::submission(
            &content,
            metadata.into(),
            display.submission,
            enabled.clone(),
        )?;
        if self.clearable {
            let clear_enabled = enabled.clone();
            let clear_readonly = readonly.clone();
            let available =
                scope.bond(move || clear_enabled.get() && !clear_readonly.get() && has_value());
            let style = crate::input_actions::action_style(common, 1);
            let weak = scope.downgrade();
            glory::ui::button()
                .name(self.clear_label.clone())
                .class(display.clear_class)
                .fill(crate::input_actions::glyph(
                    crate::Icon::Close,
                    common.theme.muted,
                ))
                .style(scope.bond(move || {
                    let mut style = style.clone();
                    if !has_value() {
                        style.apply_patch(StylePatch::Display(Some(Display::None)));
                    }
                    style
                }))
                .enabled(available)
                .on(glory::render::EventKind::Activate, move |_| {
                    if !available.get() {
                        return;
                    }
                    let Some(scope) = weak.upgrade() else { return };
                    let result = (|| -> Result {
                        clear()?;
                        if owner.is_alive() {
                            composite::focus_node(&scope, display_ref.get())?;
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        scope.report_error(error);
                    }
                })
                .show_in(&content)?;
        }
        let callback_open = open.clone();
        let callback_opened = opened.clone();
        let active = enabled.clone();
        let initial_focus =
            composite::id("dialog", &format!("{}-dialog", self.key), "close", "root")?;
        let mut dialog = crate::dialog(format!("{}-dialog", self.key))
            .initial_focus(initial_focus)
            .label(self.trigger_label.clone())
            .trigger_style(crate::input_actions::action_style(common, 0))
            .trigger_content({
                let color = common.theme.muted;
                move || crate::input_actions::glyph(crate::Icon::Calendar, color)
            })
            .title(self.title.clone())
            .close_label(self.close_label.clone())
            .theme(common.theme.clone())
            .size(common.size)
            .enabled(enabled)
            .open(open.source.clone())
            .content_policy(ContentPolicy::KeepMounted)
            .on_open_change(move |v| {
                if !owner.is_alive() {
                    return;
                }
                let result = open.accept(&v);
                if let Err(e) = result {
                    if let Some(scope) = weak.upgrade() {
                        scope.report_error(e);
                    }
                    return;
                }
                opened.emit(owner, v);
            })
            .content(move || {
                panel(
                    active.clone(),
                    readonly.clone(),
                    callback_open.clone(),
                    callback_opened.clone(),
                )
            });
        if let Some(reference) = self.trigger_ref {
            dialog = dialog.trigger_ref(reference);
        }
        if let Some(reference) = self.panel_ref {
            dialog = dialog.panel_ref(reference);
        }
        if common.unstyled {
            dialog = dialog.unstyled();
        }
        dialog.show_in(&content)?;
        scope.retain(content)
    }
}
