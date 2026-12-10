//! Optional file controls. References are host-owned identities, never ambient paths.
use crate::appearance::{Common, common_methods, configure, merge, observe};
use crate::composite::Callback;
use glory::render::{
    self, Change, Event, EventKind, FileConfig, FileInfo, FileOutcome, FilePreview, FileRead,
    FileRejection, FileToken, NodeId, Patch, Query, QueryToken, QueryValue, Semantics,
};
use glory::style::StylePatch;
use glory::style::{
    BorderStyle, Display, Edges, FlexDirection, Length, Limit, ObjectFit, Overflow, Style,
};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileStatus {
    #[default]
    Idle,
    Choosing,
    Selected,
    Cancelled,
    Rejected(FileRejection),
}
fn rejection_message(reason: FileRejection) -> &'static str {
    match reason {
        FileRejection::Count => "too many files selected",
        FileRejection::Type => "this file type is not accepted",
        FileRejection::Bytes => "the selected files exceed the size limit",
        FileRejection::Metadata => "the selected files have unsupported metadata",
        FileRejection::Busy => "a file operation is already in progress",
        FileRejection::Unavailable => "file selection is unavailable",
        FileRejection::Failed => "the file operation failed",
    }
}
#[derive(Clone)]
pub struct FileController {
    scope: glory::ui::WeakScope,
    node: Cage<Option<NodeId>>,
    files: Cage<Vec<FileInfo>>,
    status: Cage<FileStatus>,
    pending: Cage<Option<u64>>,
    enabled: Vary<bool>,
    completed: Callback<FileOutcome>,
    output_files: Option<Cage<Vec<FileInfo>>>,
    output_status: Option<Cage<FileStatus>>,
    changed: Callback<Vec<FileInfo>>,
}
impl FileController {
    pub fn files(&self) -> Vary<Vec<FileInfo>> {
        self.files.into()
    }
    pub fn status(&self) -> Vary<FileStatus> {
        self.status.into()
    }
    fn current(&self) -> Result<(Scope, NodeId)> {
        let scope = self.scope.upgrade().ok_or(glory::ui::Error::Gone)?;
        let node = self.node.try_get()?.ok_or(glory::ui::Error::Gone)?;
        Ok((scope, node))
    }
    fn set_status(&self, status: FileStatus) -> Result {
        self.status.try_revise(|v| *v = status)?;
        if let Some(output) = self.output_status {
            output.try_revise(|v| *v = status)?;
        }
        Ok(())
    }
    fn set_files(&self, files: Vec<FileInfo>) -> Result {
        let output_value = self.output_files.map(|_| files.clone());
        self.files.try_revise(|v| *v = files)?;
        if let Some(output) = self.output_files {
            output.try_revise(|v| *v = output_value.unwrap_or_default())?;
        }
        Ok(())
    }
    fn reset(&self) -> Result {
        self.pending.try_revise(|v| *v = None)?;
        self.set_files(Vec::new())?;
        self.set_status(FileStatus::Idle)
    }
    /// Programmatic clear is silent; it does not imitate a user selection callback.
    /// Open the native chooser from an application-owned user gesture.
    /// Disabled controls and an outstanding chooser do not start another request.
    pub fn open_picker(&self) -> Result {
        let (scope, node) = self.current()?;
        if !self.enabled.try_get()? || self.pending.try_get()?.is_some() {
            return Ok(());
        }
        match scope.pick_files(node) {
            Ok(request) => {
                self.pending.try_revise(|p| *p = Some(request))?;
                self.set_status(FileStatus::Choosing)
            }
            Err(glory::ui::Error::Render(render::Error::Unsupported(_))) => {
                self.set_status(FileStatus::Rejected(FileRejection::Unavailable))?;
                self.completed.emit(
                    scope.id(),
                    FileOutcome::Rejected(FileRejection::Unavailable),
                );
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
    pub fn clear(&self) -> Result {
        let (scope, node) = self.current()?;
        scope.clear_files(node)?;
        self.reset()
    }
    fn clear_by_user(&self) -> Result {
        let (scope, node) = self.current()?;
        if self.files.try_with(Vec::is_empty)? {
            return Ok(());
        }
        scope.clear_files(node)?;
        self.reset()?;
        crate::composite::focus_node(&scope, Some(node))?;
        self.changed.emit(scope.id(), Vec::new());
        Ok(())
    }
    pub fn remove(&self, file: FileToken) -> Result {
        self.ensure(file)?;
        let (scope, _) = self.current()?;
        scope.remove_file(file)?;
        let files = self.files.try_with(|files| {
            files
                .iter()
                .filter(|info| info.token != file)
                .cloned()
                .collect::<Vec<_>>()
        })?;
        let empty = files.is_empty();
        self.set_files(files)?;
        self.set_status(if empty {
            FileStatus::Idle
        } else {
            FileStatus::Selected
        })
    }
    fn ensure(&self, file: FileToken) -> Result {
        let (_, node) = self.current()?;
        if file.node != node
            || !self
                .files
                .try_with(|files| files.iter().any(|info| info.token == file))?
        {
            return Err(render::Error::Unsupported(
                "file reference is not selected by this controller",
            )
            .into());
        }
        Ok(())
    }
    pub fn read(
        &self,
        request: FileRead,
        reply: impl FnOnce(std::result::Result<Vec<u8>, render::Error>) + 'static,
    ) -> Result<QueryToken> {
        let (scope, _) = self.current()?;
        self.read_in(&scope, request, reply)
    }
    pub fn read_in(
        &self,
        scope: &Scope,
        request: FileRead,
        reply: impl FnOnce(std::result::Result<Vec<u8>, render::Error>) + 'static,
    ) -> Result<QueryToken> {
        self.ensure(request.file)?;
        request.validate()?;
        scope.request(Query::FileRead(request), move |result| {
            reply(result.and_then(|value| match value {
                QueryValue::FileBytes(chunk) => Ok(chunk.bytes),
                _ => Err(render::Error::InvalidResponse("file read result kind")),
            }))
        })
    }
    pub fn preview(
        &self,
        file: FileToken,
        reply: impl FnOnce(std::result::Result<Option<FilePreview>, render::Error>) + 'static,
    ) -> Result<QueryToken> {
        let (scope, _) = self.current()?;
        self.preview_in(&scope, file, reply)
    }
    pub fn preview_in(
        &self,
        scope: &Scope,
        file: FileToken,
        reply: impl FnOnce(std::result::Result<Option<FilePreview>, render::Error>) + 'static,
    ) -> Result<QueryToken> {
        self.ensure(file)?;
        scope.request(Query::FilePreview(file), move |result| {
            reply(result.and_then(|value| match value {
                QueryValue::FilePreview(preview) => Ok(preview.map(|value| *value)),
                _ => Err(render::Error::InvalidResponse("file preview result kind")),
            }))
        })
    }
}
pub struct FileButton {
    common: Common,
    field: Option<crate::FieldControl>,
    label: Vary<String>,
    configuration: Vary<FileConfig>,
    files_ref: Option<Cage<Vec<FileInfo>>>,
    status_ref: Option<Cage<FileStatus>>,
    controller_ref: Option<Cage<Option<FileController>>>,
    changed: Option<Box<dyn FnMut(Vec<FileInfo>)>>,
    result: Option<Box<dyn FnMut(FileOutcome)>>,
    force_drop: bool,
    input_summary: bool,
}
pub fn file_button() -> FileButton {
    FileButton {
        common: Common::default(),
        field: None,
        label: "Choose file".into(),
        configuration: FileConfig::default().into(),
        files_ref: None,
        status_ref: None,
        controller_ref: None,
        changed: None,
        result: None,
        force_drop: false,
        input_summary: false,
    }
}
impl FileButton {
    common_methods!();
    pub fn label(mut self, label: impl Into<Vary<String>>) -> Self {
        self.label = label.into();
        self
    }
    pub fn configuration(mut self, configuration: impl Into<Vary<FileConfig>>) -> Self {
        self.configuration = configuration.into();
        self
    }
    /// Output only; external writes never prepopulate host file references.
    pub fn files_ref(mut self, value: Cage<Vec<FileInfo>>) -> Self {
        self.files_ref = Some(value);
        self
    }
    pub fn status_ref(mut self, value: Cage<FileStatus>) -> Self {
        self.status_ref = Some(value);
        self
    }
    pub fn controller_ref(mut self, value: Cage<Option<FileController>>) -> Self {
        self.controller_ref = Some(value);
        self
    }
    pub fn on_files(mut self, callback: impl FnMut(Vec<FileInfo>) + 'static) -> Self {
        self.changed = Some(Box::new(callback));
        self
    }
    pub fn on_result(mut self, callback: impl FnMut(FileOutcome) + 'static) -> Self {
        self.result = Some(Box::new(callback));
        self
    }
}
fn label(value: &str) -> Result<String> {
    if value.len() > 4096 {
        return Err(render::Error::InvalidProps("file label exceeds 4096 UTF-8 bytes").into());
    }
    let value = render::normalize_text(value, true);
    if value.is_empty() || value.len() > 4096 {
        return Err(render::Error::InvalidProps(
            "file label is empty or exceeds canonical byte budget",
        )
        .into());
    }
    Ok(value.into_owned())
}
fn configuration(value: &FileConfig, force_drop: bool) -> Result<FileConfig> {
    value.validate()?;
    let mut value = value.clone();
    value.drop |= force_drop;
    Ok(value)
}
impl FileButton {
    fn build_control(&mut self, scope: &Scope) -> Result<FileController> {
        let initial_config = self
            .configuration
            .try_with(|value| configuration(value, self.force_drop))??;
        let initial_label = self.label.try_with(|value| label(value))??;
        if self.input_summary
            && self.common.name.is_none()
            && !self
                .field
                .as_ref()
                .is_some_and(crate::FieldControl::has_label)
        {
            self.common.name = Some(
                crate::composite::validated(scope, &self.label, |value| label(value).map(|_| ()))?
                    .into(),
            );
        }
        let reference = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let files = scope.cage(Vec::new());
        let status = scope.cage(FileStatus::Idle);
        let pending = scope.cage(None);
        let changed = Callback::new(self.changed.take());
        let completed = Callback::new(self.result.take());
        let control = FileController {
            enabled: self.common.enabled.clone(),
            completed: completed.clone(),
            scope: scope.downgrade(),
            node: reference,
            files,
            status,
            pending,
            output_files: self.files_ref,
            output_status: self.status_ref,
            changed: changed.clone(),
        };
        control.reset()?;
        let changed_cleanup = changed.clone();
        let completed_cleanup = completed.clone();
        scope.on_cleanup(move || {
            changed_cleanup.clear();
            completed_cleanup.clear();
        })?;
        if let Some(output) = self.controller_ref {
            output.try_revise(|value| *value = Some(control.clone()))?;
            scope.on_cleanup(move || {
                let _ = output.try_revise(|value| *value = None);
            })?;
        }
        let output_files = self.files_ref;
        let output_status = self.status_ref;
        scope.on_cleanup(move || {
            if let Some(output) = output_files {
                let _ = output.try_revise(Vec::clear);
            }
            if let Some(output) = output_status {
                let _ = output.try_revise(|v| *v = FileStatus::Idle);
            }
        })?;
        let config_source = self.configuration.clone();
        let label_source = self.label.clone();
        let mut accepted_config = initial_config.clone();
        let mut accepted_label = initial_label.clone();
        let force_drop = self.force_drop;
        let input_summary = self.input_summary;
        let weak = scope.downgrade();
        let driver = control.clone();
        scope.structural(move || {
            let Some(scope) = weak.upgrade() else {
                return;
            };
            let result = (|| -> Result {
                let next = config_source.try_with(|value| configuration(value, force_drop))??;
                let placeholder = label_source.try_with(|value| label(value))??;
                let text = if input_summary {
                    files.try_with(|files| match files.first() {
                        None => placeholder,
                        Some(file) if files.len() == 1 => file.name.clone(),
                        Some(file) => format!("{}, +{} more", file.name, files.len() - 1),
                    })?
                } else {
                    placeholder
                };
                let Some(node) = reference.try_get()? else {
                    return Ok(());
                };
                if next != accepted_config {
                    scope.set_file_configuration(node, next.clone())?;
                    accepted_config = next;
                    driver.reset()?;
                }
                if text != accepted_label {
                    scope.patch(node, Patch::Label(Change::Set(text.clone())))?;
                    accepted_label = text;
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        let field = crate::field::control_metadata(
            scope,
            self.field.as_ref(),
            self.common.name.is_some(),
            false.into(),
            false.into(),
            false.into(),
        );
        let busy = scope.bond(move || {
            let mut metadata = field.get().unwrap_or_default();
            // A capability-backed file picker is a button. The surrounding
            // fieldset owns validation, while the button announces its feedback.
            metadata.described_by = metadata.error_message.take().or(metadata.described_by);
            metadata.required = false;
            metadata.invalid = false;
            metadata.readonly = false;
            metadata.form_control = None;
            metadata.busy = Some(status.get() == FileStatus::Choosing);
            Some(metadata)
        });
        let overrides = self.common.style.clone();
        let enabled = self.common.enabled.clone();
        let theme = self.common.theme.clone();
        let plain = self.common.unstyled;
        self.common.style = scope
            .bond(move || {
                let mut state = Style::new();
                if !plain && !enabled.get() {
                    state.apply_patch(StylePatch::Color(Some(theme.disabled_text)));
                    state.apply_patch(StylePatch::Background(Some(theme.disabled)));
                }
                merge(state, overrides.get())
            })
            .into();
        let base = self.common.theme.control(self.common.size);
        let base = if self.force_drop {
            base.min_height(Length::Px(96.))
                .padding(Edges::all(20.))
                .border_style(BorderStyle::Solid)
        } else {
            base
        };
        let mut inner = configure!(
            self.common,
            glory::ui::file()
                .configuration(initial_config)
                .label(initial_label),
            scope,
            "sapid-file-button",
            base
        )
        .enabled(self.common.enabled.clone())
        .node_ref(reference)
        .semantics(busy);
        let owner = scope.id();
        let mut activate = self
            .common
            .handlers
            .remove(&EventKind::Activate)
            .unwrap_or_default();
        let driver = control.clone();
        let active = self.common.enabled.clone();
        let weak = scope.downgrade();
        inner = inner.on(EventKind::Activate, move |event| {
            let Some(scope) = weak.upgrade() else {
                return;
            };
            match active.try_get() {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => {
                    scope.report_error(error);
                    return;
                }
            }
            let result = driver.open_picker();
            if let Err(error) = result {
                scope.report_error(error);
                return;
            }
            observe(&mut activate, owner, event);
        });
        let mut observed = self
            .common
            .handlers
            .remove(&EventKind::Files)
            .unwrap_or_default();
        let driver = control.clone();
        let weak = scope.downgrade();
        inner = inner.on(EventKind::Files, move |event| {
            let Some(scope) = weak.upgrade() else {
                return;
            };
            let result = (|| -> Result {
                if let Event::Files(result) = &event {
                    if result.request.is_some()
                        || matches!(result.outcome, FileOutcome::Selected(_))
                    {
                        pending.try_revise(|value| *value = None)?;
                    }
                    match &result.outcome {
                        FileOutcome::Selected(selected) => {
                            driver.set_files(selected.clone())?;
                            driver.set_status(FileStatus::Selected)?;
                            changed.emit(owner, selected.clone());
                        }
                        FileOutcome::Cancelled => driver.set_status(FileStatus::Cancelled)?,
                        FileOutcome::Rejected(reason) => {
                            if pending.try_get()?.is_none() {
                                driver.set_status(FileStatus::Rejected(*reason))?;
                            }
                        }
                    }
                    completed.emit(owner, result.outcome.clone());
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
                return;
            }
            observe(&mut observed, owner, event);
        });
        for (kind, mut handlers) in std::mem::take(&mut self.common.handlers) {
            inner = inner.on(kind, move |event| observe(&mut handlers, owner, event));
        }
        inner.show_in(scope)?;
        Ok(control)
    }
}
impl Widget for FileButton {
    fn build(&mut self, scope: &Scope) -> Result {
        self.build_control(scope).map(|_| ())
    }
}

/// One selected host reference with metadata, independently named removal, and
/// an optional on-demand bounded image preview. No path is opened implicitly.
pub struct FileAttachment {
    common: Common,
    info: FileInfo,
    controller: FileController,
    preview: bool,
}
pub fn file_attachment(info: FileInfo, controller: FileController) -> FileAttachment {
    FileAttachment {
        common: Common::default(),
        info,
        controller,
        preview: false,
    }
}
impl FileAttachment {
    common_methods!();
    pub fn preview(mut self, value: bool) -> Self {
        self.preview = value;
        self
    }
}
impl Widget for FileAttachment {
    fn build(&mut self, scope: &Scope) -> Result {
        self.info.validate()?;
        self.controller.ensure(self.info.token)?;
        let info = self.info.clone();
        let controller = self.controller.clone();
        let enabled = self.common.enabled.clone();
        let theme = self.common.theme.clone();
        let plain = self.common.unstyled;
        let base = Style::new()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .min_width(Length::Px(0.))
            .gap(6.)
            .overflow_x(Overflow::Auto);
        let base = if plain {
            base
        } else {
            let mut value = base.padding(Edges::all(8.)).radius(theme.radius);
            value.apply_patch(StylePatch::Background(Some(theme.surface)));
            value.apply_patch(StylePatch::Color(Some(theme.foreground)));
            value
        };
        let mut row = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-file-attachment",
            base
        )
        .fill(
            glory::ui::text()
                .class("sapid-file-name")
                .content(info.name.clone()),
        )
        .fill(
            glory::ui::text()
                .class("sapid-file-metadata")
                .content(format!(
                    "{} · {} bytes",
                    if info.media_type.is_empty() {
                        "Unknown type"
                    } else {
                        &info.media_type
                    },
                    info.size
                )),
        );
        let remove = controller.clone();
        let weak = scope.downgrade();
        let token = info.token;
        let mut button = crate::button()
            .theme(theme.clone())
            .enabled(enabled.clone())
            .label("Remove")
            .name(format!("Remove {}", info.name))
            .class("sapid-file-remove")
            .on_press(move || {
                let Some(scope) = weak.upgrade() else {
                    return;
                };
                if let Err(error) = remove.remove(token) {
                    scope.report_error(error);
                }
            });
        if plain {
            button = button.unstyled();
        }
        row = row.fill(button);
        if self.preview {
            let state = scope.cage(None::<FilePreview>);
            let feedback = scope.cage(String::new());
            let pending = scope.cage(false);
            let weak = scope.downgrade();
            let request = controller.clone();
            let usable = enabled.clone();
            let mut button = crate::button()
                .theme(theme.clone())
                .enabled(scope.bond(move || usable.get() && !pending.get()))
                .label("Preview")
                .name(format!("Preview {}", info.name))
                .class("sapid-file-preview-request")
                .on_press(move || {
                    let Some(scope) = weak.upgrade() else {
                        return;
                    };
                    if pending.get() {
                        return;
                    }
                    pending.revise(|value| *value = true);
                    feedback.revise(String::clear);
                    let reply = request.preview_in(&scope, token, move |result| {
                        let _ = pending.try_revise(|value| *value = false);
                        match result {
                            Ok(Some(value)) => {
                                let _ = state.try_revise(|current| *current = Some(value));
                            }
                            Ok(None) => {
                                let _ = feedback.try_revise(|value| {
                                    *value = "Preview unavailable for this format".into()
                                });
                            }
                            Err(_) => {
                                let _ = feedback
                                    .try_revise(|value| *value = "Preview unavailable".into());
                            }
                        }
                    });
                    if let Err(error) = reply {
                        pending.revise(|value| *value = false);
                        feedback.revise(|value| *value = format!("Preview unavailable: {error}"));
                    }
                });
            if plain {
                button = button.unstyled();
            }
            row = row.fill(button).fill(
                glory::ui::text()
                    .class("sapid-file-preview-feedback")
                    .content(feedback),
            );
            let alternative = format!("Preview of {}", info.name);
            row = row.fill(glory::ui::when(
                scope.bond(move || state.get().is_some()),
                move || {
                    let state = state.get().expect("preview branch");
                    crate::image(state.source)
                        .alt(alternative.clone())
                        .theme(theme.clone())
                        .class("sapid-file-preview")
                        .width(Length::Px(120.))
                        .height(Length::Px(90.))
                        .fit(ObjectFit::Contain)
                },
            ));
        }
        row.show_in(scope)
    }
}

/// FileInput and Dropzone share the same real control and reference controller.
/// Attachments are siblings of the button, never interactive button children.
type AttachmentFactory = Box<dyn FnMut(FileInfo, FileController) -> Box<dyn Widget>>;
pub struct FileInput {
    button: FileButton,
    drop: bool,
    preview: bool,
    description: Option<crate::composite::Factory>,
    attachment: Option<AttachmentFactory>,
    clearable: bool,
    show_attachments: bool,
    loading: Option<Vary<bool>>,
}
pub type Dropzone = FileInput;
pub fn file_input() -> FileInput {
    let mut button = file_button();
    button.input_summary = true;
    FileInput {
        button,
        drop: false,
        preview: false,
        description: None,
        attachment: None,
        clearable: false,
        show_attachments: true,
        loading: None,
    }
}
pub fn dropzone() -> Dropzone {
    let mut value = file_input();
    value.drop = true;
    value.button.force_drop = true;
    value.button.input_summary = false;
    value.button.label = "Drop files or choose files".into();
    value
}
macro_rules! file_composite_methods {
    () => {
        pub fn theme(mut self, value: crate::Theme) -> Self {
            self.button = self.button.theme(value);
            self
        }
        pub fn size(mut self, value: crate::Size) -> Self {
            self.button = self.button.size(value);
            self
        }
        pub fn unstyled(mut self) -> Self {
            self.button = self.button.unstyled();
            self
        }
        pub fn class(mut self, value: impl Into<Vary<String>>) -> Self {
            self.button = self.button.class(value);
            self
        }
        pub fn style(mut self, value: impl Into<Vary<Style>>) -> Self {
            self.button = self.button.style(value);
            self
        }
        pub fn name(mut self, value: impl Into<Vary<String>>) -> Self {
            self.button = self.button.name(value);
            self
        }
        pub fn enabled(mut self, value: impl Into<Vary<bool>>) -> Self {
            self.button = self.button.enabled(value);
            self
        }
        pub fn focus(mut self, value: glory::render::FocusMode) -> Self {
            self.button = self.button.focus(value);
            self
        }
        pub fn node_ref(mut self, value: Cage<Option<NodeId>>) -> Self {
            self.button = self.button.node_ref(value);
            self
        }
        pub fn label(mut self, value: impl Into<Vary<String>>) -> Self {
            self.button = self.button.label(value);
            self
        }
        pub fn configuration(mut self, value: impl Into<Vary<FileConfig>>) -> Self {
            self.button = self.button.configuration(value);
            self
        }
        pub fn files_ref(mut self, value: Cage<Vec<FileInfo>>) -> Self {
            self.button = self.button.files_ref(value);
            self
        }
        pub fn status_ref(mut self, value: Cage<FileStatus>) -> Self {
            self.button = self.button.status_ref(value);
            self
        }
        pub fn controller_ref(mut self, value: Cage<Option<FileController>>) -> Self {
            self.button = self.button.controller_ref(value);
            self
        }
        pub fn on_files(mut self, value: impl FnMut(Vec<FileInfo>) + 'static) -> Self {
            self.button = self.button.on_files(value);
            self
        }
        pub fn on_result(mut self, value: impl FnMut(FileOutcome) + 'static) -> Self {
            self.button = self.button.on_result(value);
            self
        }
        pub fn on(mut self, kind: EventKind, value: impl FnMut(Event) + 'static) -> Self {
            self.button = self.button.on(kind, value);
            self
        }
    };
}
impl FileInput {
    file_composite_methods!();
    /// Associate the picker button with its enclosing field label and messages.
    pub fn field(mut self, field: crate::FieldControl) -> Self {
        self.button.common.theme = field.theme.clone();
        self.button.common.size = field.size;
        self.button.common.unstyled = field.unstyled;
        self.button.field = Some(field);
        self
    }
    pub fn clearable(mut self, value: bool) -> Self {
        self.clearable = value;
        self
    }
    /// Hide attachment rows without changing the selected host references.
    /// Prevent new selections and display a busy indicator while processing.
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.loading = Some(value.into());
        self
    }
    pub fn show_attachments(mut self, value: bool) -> Self {
        self.show_attachments = value;
        self
    }
    /// Enable explicit Preview buttons. The host validates image headers before publishing a preview resource.
    pub fn previews(mut self, value: bool) -> Self {
        self.preview = value;
        self
    }
    pub fn description<W: Widget>(mut self, mut factory: impl FnMut() -> W + 'static) -> Self {
        self.description = Some(Box::new(move || Box::new(factory())));
        self
    }
    /// Called once per newly accepted token, outside graph borrows. Retained tokens
    /// preserve the attachment Owner; removal/clear retires it and its queries.
    pub fn attachment<W: Widget>(
        mut self,
        mut factory: impl FnMut(FileInfo, FileController) -> W + 'static,
    ) -> Self {
        self.attachment = Some(Box::new(move |info, controller| {
            Box::new(factory(info, controller))
        }));
        self
    }
}
impl Widget for FileInput {
    fn build(&mut self, scope: &Scope) -> Result {
        if let Some(field) = &self.button.field {
            let enabled = field.enabled(scope, self.button.common.enabled.clone());
            let readonly = field.readonly_state(scope, false.into());
            self.button.common.enabled =
                scope.bond(move || enabled.get() && !readonly.get()).into();
        }
        if let Some(loading) = self.loading.clone() {
            let enabled = self.button.common.enabled.clone();
            self.button.common.enabled = scope.bond(move || enabled.get() && !loading.get()).into();
        }
        // Validate both sources before creating the wrapper or invoking slots.
        self.button
            .configuration
            .try_with(|value| configuration(value, self.button.force_drop))??;
        self.button.label.try_with(|value| label(value))??;
        let reference = scope.cage(None);
        let mut frame = glory::ui::view()
            .node_ref(reference)
            .class(if self.drop {
                "sapid-dropzone"
            } else {
                "sapid-file-input"
            })
            .style(
                Style::new()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .min_width(Length::Px(0.))
                    .max_width(Limit::Percent(100.))
                    .gap(8.),
            );
        let busy = self.loading.clone();
        if let Some(loading) = self.loading.clone() {
            let visible = loading.clone();
            let theme = self.button.common.theme.clone();
            frame = frame
                .semantics(scope.bond(move || {
                    Some(Box::new(Semantics {
                        busy: Some(loading.get()),
                        ..Default::default()
                    }))
                }))
                .fill(glory::ui::when(visible, move || {
                    crate::loader()
                        .theme(theme.clone())
                        .class("sapid-dropzone-loading")
                        .name("Processing files")
                }));
        }
        if let Some(field) = &self.button.field {
            let states = field.metadata(scope, false, false.into(), false.into(), false.into());
            frame = frame
                .field_part(render::FieldPart::Fieldset)
                .semantics(scope.bond(move || {
                    let state = states.get().unwrap_or_default();
                    Some(Box::new(Semantics {
                        busy: busy.as_ref().map(Vary::get),
                        field_part: Some(render::FieldPart::Fieldset),
                        labelled_by: state.labelled_by,
                        described_by: state.described_by,
                        error_message: state.error_message,
                        invalid: state.invalid,
                        ..Default::default()
                    }))
                }));
        }
        frame.show_in(scope)?;
        let root = reference.get().ok_or(glory::ui::Error::Gone)?;
        let child = scope.child_in(root)?;
        if let Some(factory) = self.description.as_mut() {
            factory().show_in(&child)?;
        }
        let theme = self.button.common.theme.clone();
        let plain = self.button.common.unstyled;
        let enabled = self.button.common.enabled.clone();
        let row_scope = if !self.drop {
            let reference = child.cage(None);
            glory::ui::view()
                .class("sapid-file-input-control")
                .node_ref(reference)
                .style(
                    Style::new()
                        .position(glory::style::Position::Relative)
                        .width(Length::Percent(100.))
                        .min_width(Length::Px(0.)),
                )
                .show_in(&child)?;
            let overrides = self.button.common.style.clone();
            let clearable = self.clearable;
            let default_padding = theme
                .control(self.button.common.size)
                .get_padding()
                .unwrap_or(Edges::all(0.));
            self.button.common.style = child
                .bond(move || {
                    let mut style = overrides.get();
                    style.apply_patch(StylePatch::Width(
                        style.get_width().or(Some(Length::Percent(100.))),
                    ));
                    style.apply_patch(StylePatch::Display(
                        style.get_display().or(Some(Display::Flex)),
                    ));
                    style.apply_patch(StylePatch::Align(
                        style.get_align().or(Some(glory::style::Align::Center)),
                    ));
                    style.apply_patch(StylePatch::MinWidth(
                        style.get_min_width().or(Some(Length::Px(0.))),
                    ));
                    style.apply_patch(StylePatch::Justify(
                        style.get_justify().or(Some(glory::style::Justify::Start)),
                    ));
                    style
                        .get_white_space()
                        .get_or_insert(glory::style::WhiteSpace::NoWrap);
                    style.apply_patch(StylePatch::OverflowX(
                        style.get_overflow_x().or(Some(Overflow::Hidden)),
                    ));
                    if clearable {
                        let mut padding = style.get_padding().unwrap_or(default_padding);
                        padding.right = padding.right.max(36.);
                        style.apply_patch(StylePatch::Padding(Some(padding)));
                    }
                    style
                })
                .into();
            Some(child.child_in(reference.get().ok_or(glory::ui::Error::Gone)?)?)
        } else {
            None
        };
        let picker_scope = row_scope.as_ref().unwrap_or(&child);
        let controller = self.button.build_control(picker_scope)?;
        let current = controller.files();
        if self.clearable {
            let selected = current.clone();
            let cap_selection = current.clone();
            let cap_style = self.button.common.style.clone();
            let cap_enabled = enabled.clone();
            let cap_theme = theme.clone();
            glory::ui::view()
                .class("sapid-file-input-endcap")
                .semantics(Some(Box::new(Semantics {
                    inert: true,
                    ..Default::default()
                })))
                .style(picker_scope.bond(move || {
                    let mut style = Style::new()
                        .display(if cap_selection.with(|files| files.is_empty()) {
                            Display::None
                        } else {
                            Display::Block
                        })
                        .position(glory::style::Position::Absolute)
                        .right(Length::Px(1.))
                        .top(Length::Px(1.))
                        .bottom(Length::Px(1.))
                        .width(Length::Px(35.))
                        .radius((cap_theme.radius - 1.).max(0.))
                        .pointer_events(glory::style::PointerEvents::None);
                    if !plain {
                        style.apply_patch(StylePatch::Background(
                            cap_style
                                .get()
                                .get_background()
                                .or(Some(if cap_enabled.get() {
                                    cap_theme.input
                                } else {
                                    cap_theme.disabled
                                })),
                        ));
                    }
                    style
                }))
                .show_in(picker_scope)?;
            let clear = controller.clone();
            let active = enabled.clone();
            let weak = picker_scope.downgrade();
            let height = theme
                .control(self.button.common.size)
                .get_min_height()
                .unwrap_or(Length::Px(36.));
            let top = match height {
                Length::Px(height) => ((height - 24.) / 2.).max(0.),
                _ => 6.,
            };
            crate::close_button()
                .theme(theme.clone())
                .icon(crate::input_actions::glyph(crate::Icon::Close, theme.muted))
                .name("Clear selected files")
                .class("sapid-file-input-clear")
                .enabled(enabled.clone())
                .style(picker_scope.bond(move || {
                    Style::new()
                        .display(if selected.with(|files| files.is_empty()) {
                            Display::None
                        } else {
                            Display::Flex
                        })
                        .position(glory::style::Position::Absolute)
                        .right(Length::Px(6.))
                        .top(Length::Px(top))
                        .width(Length::Px(24.))
                        .min_width(Length::Px(24.))
                        .height(Length::Px(24.))
                        .min_height(Length::Px(24.))
                }))
                .on_press(move || {
                    let Some(scope) = weak.upgrade() else { return };
                    let result =
                        active
                            .try_get()
                            .map_err(glory::ui::Error::from)
                            .and_then(|enabled| {
                                if enabled {
                                    clear.clear_by_user()
                                } else {
                                    Ok(())
                                }
                            });
                    if let Err(error) = result {
                        scope.report_error(error);
                    }
                })
                .show_in(picker_scope)?;
        }
        if let Some(row) = row_scope {
            child.retain(row)?;
        }
        let status_files = current.clone();
        let status = controller.status();
        let compact = !self.show_attachments && !self.drop;
        let visible_status = status.clone();
        glory::ui::text()
            .class(child.bond(move || {
                if compact
                    && matches!(
                        visible_status.get(),
                        FileStatus::Idle | FileStatus::Selected
                    )
                {
                    "sapid-file-status sapid-file-status-compact".to_owned()
                } else {
                    "sapid-file-status".to_owned()
                }
            }))
            .content(child.bond(move || match status.get() {
                FileStatus::Idle => "No files selected".into(),
                FileStatus::Choosing => "Choosing files".into(),
                FileStatus::Selected => {
                    let count = status_files.with(|files| files.len());
                    format!(
                        "{count} {} selected",
                        if count == 1 { "file" } else { "files" }
                    )
                }
                FileStatus::Cancelled => "Selection cancelled".into(),
                FileStatus::Rejected(reason) => {
                    format!("Files rejected: {}", rejection_message(reason))
                }
            }))
            .show_in(&child)?;
        let preview = self.preview;
        if !self.show_attachments {
            scope.retain(child)?;
            return Ok(());
        }
        let mut factory = self.attachment.take();
        glory::ui::each(current)
            .key(|info| info.token)
            .children(move |entry| {
                let info = entry.value;
                let controller = controller.clone();
                let info = info.get();
                if let Some(factory) = factory.as_mut() {
                    factory(info, controller)
                } else {
                    let mut attachment = file_attachment(info, controller)
                        .theme(theme.clone())
                        .enabled(enabled.clone())
                        .preview(preview);
                    if plain {
                        attachment = attachment.unstyled();
                    }
                    Box::new(attachment) as Box<dyn Widget>
                }
            })
            .show_in(&child)?;
        scope.retain(child)?;
        Ok(())
    }
}

impl Default for FileButton {
    fn default() -> Self {
        file_button()
    }
}

impl Default for FileInput {
    fn default() -> Self {
        file_input()
    }
}
