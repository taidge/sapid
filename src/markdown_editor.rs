//! Source-owned Markdown editing; the preview never rewrites accepted content.
use crate::appearance::{Common, common_methods};
use crate::state::Value;
use glory::render::Semantics;
use glory::style::{BorderStyle, Display, Edges, FlexDirection, FlexWrap, Length, Style};
use glory::ui::markdown::{Command, MAX_MARKDOWN_BYTES, MarkdownController};
use glory::ui::{Children, IntoChildren, Result, Widget};
use glory::{Cage, Scope, Vary};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkdownMode {
    Source,
    Preview,
    #[default]
    Live,
}

type Preview = Rc<dyn Fn(String) -> Box<dyn Widget>>;
pub struct MarkdownEditor {
    common: Common,
    namespace: Option<String>,
    value: Value<String>,
    mode: Value<MarkdownMode>,
    readonly: Vary<bool>,
    placeholder: Vary<String>,
    max_bytes: usize,
    changed: Option<Box<dyn FnMut(String)>>,
    mode_changed: Option<Box<dyn FnMut(MarkdownMode)>>,
    controller: Option<Cage<Option<MarkdownController>>>,
    labels: BTreeMap<String, Vary<String>>,
    preview: Option<Preview>,
    extra: Option<Children>,
}
pub fn markdown_editor() -> MarkdownEditor {
    MarkdownEditor {
        common: Common::default(),
        namespace: None,
        value: Value::default(),
        mode: Value::default(),
        readonly: false.into(),
        placeholder: String::new().into(),
        max_bytes: MAX_MARKDOWN_BYTES,
        changed: None,
        mode_changed: None,
        controller: None,
        labels: BTreeMap::new(),
        preview: None,
        extra: None,
    }
}
impl MarkdownEditor {
    common_methods!();
    /// Set a stable token for this editor's menu and dialog IDs. Supply distinct
    /// tokens when editors in independent Glory apps share a document. Use up
    /// to 44 ASCII letters, digits, hyphens or underscores.
    pub fn namespace(mut self, namespace: impl Into<String>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }
    pub fn value(mut self, value: impl Into<Vary<String>>) -> Self {
        self.value.source = Some(value.into());
        self
    }
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value.default = value.into();
        self
    }
    pub fn mode(mut self, value: impl Into<Vary<MarkdownMode>>) -> Self {
        self.mode.source = Some(value.into());
        self
    }
    pub fn default_mode(mut self, value: MarkdownMode) -> Self {
        self.mode.default = value;
        self
    }
    pub fn readonly(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.readonly = value.into();
        self
    }
    pub fn placeholder(mut self, value: impl Into<Vary<String>>) -> Self {
        self.placeholder = value.into();
        self
    }
    pub fn max_bytes(mut self, value: usize) -> Self {
        self.max_bytes = value;
        self
    }
    pub fn on_value_change(mut self, callback: impl FnMut(String) + 'static) -> Self {
        self.changed = Some(Box::new(callback));
        self
    }
    pub fn on_mode_change(mut self, callback: impl FnMut(MarkdownMode) + 'static) -> Self {
        self.mode_changed = Some(Box::new(callback));
        self
    }
    pub fn controller_ref(mut self, reference: Cage<Option<MarkdownController>>) -> Self {
        self.controller = Some(reference);
        self
    }
    /// Override an accessible label, keyed by the English default shown in docs.
    pub fn label(mut self, key: impl Into<String>, value: impl Into<Vary<String>>) -> Self {
        self.labels.insert(key.into(), value.into());
        self
    }
    /// Supply an application-owned, authenticated image/link preview if required.
    pub fn render_preview(mut self, render: impl Fn(String) -> Box<dyn Widget> + 'static) -> Self {
        self.preview = Some(Rc::new(render));
        self
    }
    pub fn toolbar_extra(mut self, children: impl IntoChildren) -> Self {
        self.extra = Some(children.into_children());
        self
    }
}
fn run(
    scope: &glory::ui::WeakScope,
    controller: Cage<Option<MarkdownController>>,
    command: Command,
) {
    if let Some(scope) = scope.upgrade()
        && let Some(controller) = controller.get_untracked()
        && let Err(error) = controller.command(command)
    {
        scope.report_error(error);
    }
}
impl Widget for MarkdownEditor {
    fn build(&mut self, scope: &Scope) -> Result {
        let id = match &self.namespace {
            Some(key) => {
                glory::render::SemanticId::new(key.as_str())?;
                format!("markdown-key-{key}")
            }
            None => format!("markdown-{}-{}", scope.id().slot(), scope.id().generation()),
        };
        let value = std::mem::take(&mut self.value).mount(scope);
        let mode = std::mem::take(&mut self.mode).mount(scope);
        let controller = self.controller.unwrap_or_else(|| scope.cage(None));
        let source = value.source.clone();
        let mode_source = mode.source.clone();
        let enabled = self.common.enabled.clone();
        let readonly = self.readonly.clone();
        let active_mode = mode.source.clone();
        let available = scope.bond(move || {
            enabled.get()
                && !readonly.get()
                && active_mode.get() != MarkdownMode::Preview
                && controller
                    .get()
                    .is_some_and(|editor| !editor.composing().get())
        });
        let labels = self.labels.clone();
        let label = |key: &str| {
            labels
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.to_owned().into())
        };
        let theme = self.common.theme.clone();
        let unstyled = self.common.unstyled;
        let mut toolbar = crate::button_group()
            .toolbar(true)
            .joined(false)
            .name(label("Markdown formatting"))
            .class("sapid-markdown-formatting")
            .theme(theme.clone());
        if unstyled {
            toolbar = toolbar.unstyled();
        }
        for (name, glyph, command) in [
            ("Bold", "B", Command::Bold),
            ("Italic", "I", Command::Italic),
            ("Strikethrough", "S", Command::Strikethrough),
            ("Inline code", "</>", Command::InlineCode),
        ] {
            let weak = scope.downgrade();
            let mut button = crate::button()
                .theme(theme.clone())
                .variant(crate::ButtonVariant::Subtle)
                .name(label(name))
                .label(glyph)
                .class(format!(
                    "sapid-markdown-action-{}",
                    name.to_lowercase().replace(' ', "-")
                ))
                .enabled(available)
                .on_press(move || run(&weak, controller, command.clone()));
            if unstyled {
                button = button.unstyled();
            }
            toolbar = toolbar.button(button);
        }
        for (name, glyph, redo) in [("Undo", "↶", false), ("Redo", "↷", true)] {
            let can = scope.bond(move || {
                available.get()
                    && controller.get().is_some_and(|editor| {
                        let history = editor.history().get();
                        if redo { history.1 } else { history.0 }
                    })
            });
            let weak = scope.downgrade();
            let mut button = crate::button()
                .theme(theme.clone())
                .variant(crate::ButtonVariant::Subtle)
                .name(label(name))
                .label(glyph)
                .enabled(can)
                .on_press(move || {
                    if let Some(scope) = weak.upgrade()
                        && let Some(editor) = controller.get_untracked()
                    {
                        let result = if redo { editor.redo() } else { editor.undo() };
                        if let Err(error) = result {
                            scope.report_error(error);
                        }
                    }
                });
            if unstyled {
                button = button.unstyled();
            }
            toolbar = toolbar.button(button);
        }
        let insert_kind = scope.cage(None::<bool>);
        let destination = scope.cage(String::new());
        let insert_base = scope.cage(String::new());
        let mut insert = crate::dropdown_menu(format!("{id}-insert"))
            .name(label("Insert Markdown"))
            .label(label("Insert"))
            .theme(theme.clone())
            .enabled(available);
        for (index, (name, command)) in [
            ("Heading 1", Command::Heading(1)),
            ("Heading 2", Command::Heading(2)),
            ("Heading 3", Command::Heading(3)),
            ("Paragraph", Command::Heading(0)),
            ("Quote", Command::Quote),
            ("Bullet list", Command::BulletList),
            ("Numbered list", Command::OrderedList),
            ("Task list", Command::TaskList),
            ("Table", Command::Table),
            ("Code block", Command::CodeBlock),
            ("Horizontal rule", Command::HorizontalRule),
            (
                "Link",
                Command::Link {
                    destination: "https://".into(),
                },
            ),
            (
                "Image",
                Command::Image {
                    destination: "https://".into(),
                },
            ),
            ("Indent", Command::Indent),
            ("Outdent", Command::Outdent),
        ]
        .into_iter()
        .enumerate()
        {
            let weak = scope.downgrade();
            let current = source.clone();
            insert = insert.item(
                crate::menu_item(format!("action-{index}"))
                    .label(label(name))
                    .on_activate(move || {
                        if matches!(command, Command::Link { .. } | Command::Image { .. }) {
                            insert_base.revise(|value| *value = current.get());
                            destination.revise(String::clear);
                            insert_kind.revise(|value| {
                                *value = Some(matches!(command, Command::Image { .. }))
                            });
                        } else {
                            run(&weak, controller, command.clone());
                        }
                    }),
            );
        }
        let dialog_title = scope.bond({
            let link = label("Insert link");
            let image = label("Insert image");
            move || {
                if insert_kind.get() == Some(true) {
                    image.get()
                } else {
                    link.get()
                }
            }
        });
        let current = source.clone();
        let valid = scope.bond(move || {
            available.get()
                && current.get() == insert_base.get()
                && glory::ui::markdown::safe_destination(&destination.get())
                && !destination.get().contains(['<', '>'])
        });
        let current = source.clone();
        let changed_message = label("Document changed. Reopen insert.");
        let message = scope.bond(move || {
            if current.get() == insert_base.get() {
                String::new()
            } else {
                changed_message.get()
            }
        });
        let weak = scope.downgrade();
        let dialog_theme = theme.clone();
        let url_label = label("URL");
        let cancel_label = label("Cancel");
        let apply_label = label("Insert");
        if unstyled {
            insert = insert.unstyled();
        }
        let mut dialog = crate::dialog(format!("{id}-url"))
            .theme(theme.clone())
            .class("sapid-markdown-url-dialog")
            .title(dialog_title)
            .close_label(label("Close"))
            .show_trigger(false)
            .open(scope.bond(move || insert_kind.get().is_some()))
            .on_open_change(move |open| {
                if !open {
                    insert_kind.revise(|value| *value = None);
                }
            })
            .content(move || {
                let weak = weak.clone();
                let mut field = crate::text_field()
                    .theme(dialog_theme.clone())
                    .name(url_label.clone())
                    .placeholder("https://example.com")
                    .value(destination)
                    .on_value_change(move |next| destination.revise(|value| *value = next));
                let mut cancel = crate::button()
                    .theme(dialog_theme.clone())
                    .variant(crate::ButtonVariant::Subtle)
                    .label(cancel_label.clone())
                    .on_press(move || insert_kind.revise(|value| *value = None));
                let mut apply = crate::button()
                    .theme(dialog_theme.clone())
                    .label(apply_label.clone())
                    .enabled(valid)
                    .on_press(move || {
                        if !valid.get_untracked() {
                            return;
                        }
                        let image = insert_kind.get_untracked() == Some(true);
                        insert_kind.revise(|value| *value = None);
                        let command = if image {
                            Command::Image {
                                destination: destination.get_untracked(),
                            }
                        } else {
                            Command::Link {
                                destination: destination.get_untracked(),
                            }
                        };
                        run(&weak, controller, command);
                    });
                if unstyled {
                    field = field.unstyled();
                    cancel = cancel.unstyled();
                    apply = apply.unstyled();
                }
                crate::stack().theme(dialog_theme.clone()).gap(12.).fill((
                    field,
                    glory::ui::text().content(message),
                    crate::group()
                        .theme(dialog_theme.clone())
                        .fill((cancel, apply)),
                ))
            });
        if unstyled {
            dialog = dialog.unstyled();
        }
        dialog.show_in(scope)?;
        let modes = [
            ("Source", MarkdownMode::Source),
            ("Live preview", MarkdownMode::Live),
            ("Preview", MarkdownMode::Preview),
        ];
        let callback = crate::composite::Callback::new(self.mode_changed.take());
        let cleaned = callback.clone();
        scope.on_cleanup(move || cleaned.clear())?;
        let buttons = modes
            .into_iter()
            .map(|(name, next)| {
                let source = mode_source.clone();
                let pressed = scope.bond(move || source.get() == next);
                let mode = mode.clone();
                let callback = callback.clone();
                let weak = scope.downgrade();
                let mut button = crate::button()
                    .theme(theme.clone())
                    .variant(crate::ButtonVariant::Subtle)
                    .class("sapid-markdown-mode")
                    .label(label(name))
                    .pressed(pressed)
                    .on_press(move || {
                        if let Some(scope) = weak.upgrade() {
                            if let Err(error) = mode.accept(&next) {
                                scope.report_error(error);
                            }
                            callback.emit(scope.id(), next);
                        }
                    });
                if unstyled {
                    button = button.unstyled();
                }
                button
            })
            .collect::<Vec<_>>();
        let output = self.common.node_ref.unwrap_or_else(|| scope.cage(None));
        let (classes, styles) = self.common.appearance(
            scope,
            "sapid-markdown-editor",
            Style {
                background: Some(theme.surface),
                color: Some(theme.foreground),
                ..Style::new()
                    .border_style(BorderStyle::Solid)
                    .border_width(Edges::all(1.))
                    .border_color(theme.border)
                    .radius(8.)
            },
        );
        glory::ui::view()
            .class(classes)
            .style(styles)
            .node_ref(output)
            .show_in(scope)?;
        let content = scope.child_in(output.get().ok_or(glory::ui::Error::Gone)?)?;
        let mut top = glory::ui::view()
            .class("sapid-markdown-toolbar")
            .style(
                Style::new()
                    .display(Display::Flex)
                    .flex_wrap(FlexWrap::Wrap)
                    .gap(4.)
                    .padding(Edges::all(4.)),
            )
            .fill((toolbar, insert));
        if let Some(extra) = self.extra.take() {
            top = top.fill(extra);
        }
        top = top.fill(
            glory::ui::view()
                .class("sapid-markdown-modes")
                .style(Style::new().display(Display::Flex).gap(2.))
                .fill(buttons),
        );
        top.show_in(&content)?;
        let body = content.cage(None);
        let mode_class = mode.source.clone();
        let layout_mode = mode.source.clone();
        glory::ui::view()
            .class(content.bond(move || {
                format!(
                    "sapid-markdown-body sapid-markdown-body-{}",
                    match mode_class.get() {
                        MarkdownMode::Source => "source",
                        MarkdownMode::Live => "live",
                        MarkdownMode::Preview => "preview",
                    }
                )
            }))
            .style(content.bond(move || {
                Style::new().display(Display::Flex).flex_direction(
                    if layout_mode.get() == MarkdownMode::Live {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    },
                )
            }))
            .node_ref(body)
            .show_in(&content)?;
        let body_scope = content.child_in(body.get().ok_or(glory::ui::Error::Gone)?)?;
        let edit_mode = mode.source.clone();
        let hidden = body_scope.bond(move || {
            Some(Box::new(Semantics {
                hidden: edit_mode.get() == MarkdownMode::Preview,
                ..Default::default()
            }))
        });
        let edit_ref = body_scope.cage(None);
        glory::ui::view()
            .class("sapid-markdown-source-pane")
            .style(Style {
                grow: Some(1.),
                ..Style::new().min_width(Length::Px(0.))
            })
            .semantics(hidden)
            .node_ref(edit_ref)
            .show_in(&body_scope)?;
        let edit_scope = body_scope.child_in(edit_ref.get().ok_or(glory::ui::Error::Gone)?)?;
        let mut changed = self.changed.take();
        let accept = value.clone();
        glory::ui::markdown::markdown_input()
            .value(source.clone())
            .name(
                self.common
                    .name
                    .clone()
                    .unwrap_or_else(|| "Markdown editor".into()),
            )
            .class("sapid-markdown-source")
            .style(if unstyled {
                Style::new()
            } else {
                Style {
                    background: Some(theme.input),
                    color: Some(theme.foreground),
                    ..Style::new()
                        .padding(Edges::all(16.))
                        .border_width(Edges::all(0.))
                }
            })
            .placeholder(self.placeholder.clone())
            .enabled(self.common.enabled.clone())
            .readonly(self.readonly.clone())
            .max_bytes(self.max_bytes)
            .controller_ref(controller)
            .on_value_change(move |next| {
                let _ = accept.accept(&next);
                if let Some(callback) = &mut changed {
                    callback(next);
                }
            })
            .build(&edit_scope)?;
        let preview_mode = mode.source.clone();
        let hidden = body_scope.bond(move || {
            Some(Box::new(Semantics {
                hidden: preview_mode.get() == MarkdownMode::Source,
                ..Default::default()
            }))
        });
        let preview_ref = body_scope.cage(None);
        glory::ui::view()
            .class("sapid-markdown-preview-pane")
            .style(Style {
                grow: Some(1.),
                ..Style::new()
                    .padding(Edges::all(16.))
                    .min_width(Length::Px(0.))
            })
            .semantics(hidden)
            .node_ref(preview_ref)
            .show_in(&body_scope)?;
        let preview_scope =
            body_scope.child_in(preview_ref.get().ok_or(glory::ui::Error::Gone)?)?;
        // Keep the mounted preview at its last visible value. Reading the mode
        // first also drops the source dependency while the pane is hidden.
        let visible_source = preview_scope.cage(None::<String>);
        let preview_mode = mode.source.clone();
        preview_scope.structural(move || {
            if preview_mode.get() != MarkdownMode::Source {
                source.with(|next| {
                    if visible_source.with_untracked(|old| old.as_ref() != Some(next)) {
                        visible_source.revise(|old| *old = Some(next.clone()));
                    }
                });
            }
        });
        if let Some(render) = self.preview.clone() {
            let rows =
                preview_scope.bond(move || visible_source.get().into_iter().collect::<Vec<_>>());
            glory::ui::each(rows)
                .key(|value| value.clone())
                .seed(move |source| render(source))
                .show_in(&preview_scope)?;
        } else {
            let source = preview_scope.bond(move || visible_source.get().unwrap_or_default());
            glory::ui::markdown::markdown_preview(source).show_in(&preview_scope)?;
        }
        body_scope.retain(edit_scope)?;
        body_scope.retain(preview_scope)?;
        content.retain(body_scope)?;
        scope.retain(content)?;
        Ok(())
    }
}
