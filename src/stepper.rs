//! Finite workflow steps. Applications own validation, submission and routing.
use crate::ContentPolicy;
use crate::appearance::{Common, common_methods, configure};
use crate::composite::{self, Callback, Factory, Item, Observers, item_methods};
use crate::state::Value;
use glory::render::{
    Current, Event, EventKind, FocusMode, NodeId, Orientation, Role, SemanticId, Semantics,
};
use glory::style::StylePatch;
use glory::style::{
    Align, Display, Edges, FlexDirection, Justify, Length, Overflow, Position, Style,
};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};
use std::rc::Rc;

pub const MAX_STEPPER_STEPS: usize = 128;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepStatus {
    #[default]
    Pending,
    Completed,
    Error,
}
pub struct Step {
    inner: Item,
    description: Vary<String>,
    status: Vary<Option<StepStatus>>,
    loading: Vary<bool>,
    optional: bool,
}
pub fn step(key: impl Into<String>) -> Step {
    Step {
        inner: Item::new(key.into()),
        description: "".into(),
        status: None.into(),
        loading: false.into(),
        optional: false,
    }
}
impl Step {
    item_methods!();
    /// Supply the custom graphic used for the selected or pending step.
    pub fn icon<W: Widget>(mut self, mut icon: impl FnMut() -> W + 'static) -> Self {
        self.inner.trigger_content = Some(Box::new(move || Box::new(icon())));
        self
    }
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.loading = value.into();
        self
    }
    pub fn description(mut self, value: impl Into<Vary<String>>) -> Self {
        self.description = value.into();
        self
    }
    /// None derives completed/pending from the accepted active step.
    pub fn status(mut self, value: impl Into<Vary<Option<StepStatus>>>) -> Self {
        self.status = value.into();
        self
    }
    pub fn optional(mut self, value: bool) -> Self {
        self.optional = value;
        self
    }
}
pub struct Stepper {
    common: Common,
    key: String,
    steps: Vec<Step>,
    active: Value<usize>,
    selectable: Vary<bool>,
    skip: Vary<bool>,
    orientation: Orientation,
    icon_size: Option<f64>,
    icon_radius: f64,
    policy: ContentPolicy,
    completed: Option<Factory>,
    completed_label: Vary<String>,
    change: Option<Box<dyn FnMut(usize)>>,
}
pub fn stepper(key: impl Into<String>) -> Stepper {
    Stepper {
        common: Common::default(),
        key: key.into(),
        steps: Vec::new(),
        active: Value::default(),
        selectable: false.into(),
        skip: false.into(),
        orientation: Orientation::Horizontal,
        icon_size: None,
        icon_radius: 999.,
        policy: ContentPolicy::KeepMounted,
        completed: None,
        completed_label: "Completed".into(),
        change: None,
    }
}
impl Stepper {
    common_methods!();
    /// Overrides the step indicator diameter and its connector geometry.
    pub fn icon_size(mut self, size: f64) -> Self {
        self.icon_size = Some(size);
        self
    }
    pub fn icon_radius(mut self, radius: f64) -> Self {
        self.icon_radius = radius;
        self
    }
    pub fn step(mut self, value: Step) -> Self {
        if self.steps.len() <= MAX_STEPPER_STEPS {
            self.steps.push(value);
        }
        self
    }
    pub fn steps(mut self, value: impl IntoIterator<Item = Step>) -> Self {
        self.steps = value.into_iter().take(MAX_STEPPER_STEPS + 1).collect();
        self
    }
    /// Zero-based; exactly the number of steps represents the completed stage.
    pub fn active(mut self, value: impl Into<Vary<usize>>) -> Self {
        self.active.source = Some(value.into());
        self
    }
    pub fn default_active(mut self, value: usize) -> Self {
        self.active.default = value;
        self
    }
    /// Explicit opt-in to selecting step headers. Body controls stay independent.
    pub fn selectable(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.selectable = value.into();
        self
    }
    /// Permit selecting beyond the immediately following step.
    pub fn allow_skip(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.skip = value.into();
        self
    }
    pub fn orientation(mut self, value: Orientation) -> Self {
        self.orientation = value;
        self
    }
    pub fn content_policy(mut self, value: ContentPolicy) -> Self {
        self.policy = value;
        self
    }
    pub fn completed<W: Widget>(mut self, mut factory: impl FnMut() -> W + 'static) -> Self {
        self.completed = Some(Box::new(move || Box::new(factory())));
        self
    }
    pub fn completed_label(mut self, value: impl Into<Vary<String>>) -> Self {
        self.completed_label = value.into();
        self
    }
    pub fn on_step_change(mut self, callback: impl FnMut(usize) + 'static) -> Self {
        self.change = Some(Box::new(callback));
        self
    }
}
fn invalid(message: &'static str) -> glory::ui::Error {
    glory::render::Error::InvalidProps(message).into()
}
fn metadata(id: SemanticId, label: SemanticId, hidden: bool) -> Option<Box<Semantics>> {
    composite::metadata(Semantics {
        id: Some(id),
        labelled_by: Some(label),
        hidden,
        ..Default::default()
    })
}

struct StepPanel {
    id: SemanticId,
    label: SemanticId,
    open: Vary<bool>,
    reference: Cage<Option<NodeId>>,
    restore: Vary<Option<NodeId>>,
    factory: Option<Factory>,
    policy: ContentPolicy,
    unstyled: bool,
}
impl Widget for StepPanel {
    fn build(&mut self, scope: &Scope) -> Result {
        let focused = scope.cage(false);
        let open = self.open.clone();
        let id = self.id.clone();
        let label = self.label.clone();
        let mut panel = glory::ui::view()
            .role(Role::Group)
            .focus(FocusMode::Programmatic)
            .node_ref(self.reference)
            .class("sapid-stepper-panel")
            .semantics(scope.bond(move || metadata(id.clone(), label.clone(), !open.get())))
            .on(EventKind::FocusWithin, move |event| {
                if let Event::FocusWithin { focused: value, .. } = event {
                    focused.revise(|old| *old = value)
                }
            });
        if !self.unstyled {
            panel = panel.style(Style::new().padding(Edges::all(12.0)));
        }
        if let Some(mut factory) = self.factory.take() {
            panel = match self.policy {
                ContentPolicy::KeepMounted => {
                    panel.fill(glory::ui::widget(move |scope| factory().show_in(scope)))
                }
                ContentPolicy::Unmount => panel.fill(glory::ui::when(self.open.clone(), factory)),
            };
        }
        panel.show_in(scope)?;
        let open = self.open.clone();
        let restore = self.restore.clone();
        let mut previous = open.try_get()?;
        let weak = scope.downgrade();
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let now = open.try_get()?;
                if previous && !now && focused.try_get()? {
                    focused.try_revise(|old| *old = false)?;
                    composite::focus_node(&scope, restore.try_get()?)?;
                }
                previous = now;
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        Ok(())
    }
}
impl Widget for Stepper {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.icon_size.is_some_and(|v| !v.is_finite() || v <= 0.)
            || !self.icon_radius.is_finite()
            || self.icon_radius < 0.
        {
            return Err(invalid(
                "stepper indicator diameter must be positive and radius nonnegative",
            ));
        }
        let count = self.steps.len();
        if count == 0 || count > MAX_STEPPER_STEPS {
            return Err(invalid("stepper requires 1..=128 steps"));
        }
        let root_id = composite::id("stepper", &self.key, "root", "root")?;
        let keys: Vec<_> = self
            .steps
            .iter()
            .map(|step| step.inner.key.clone())
            .collect();
        composite::validate_keys(&keys)?;
        let control = std::mem::take(&mut self.active).mount(scope);
        let accepted = composite::validated(scope, &control.source, move |value| {
            if *value <= count {
                Ok(())
            } else {
                Err(invalid("active step exceeds completion stage"))
            }
        })?;
        let references: Rc<Vec<_>> = Rc::new(
            self.steps
                .iter()
                .map(|step| step.inner.panel.unwrap_or_else(|| scope.cage(None)))
                .chain(std::iter::once(scope.cage(None)))
                .collect(),
        );
        let refs = references.clone();
        let restore: Vary<Option<NodeId>> = scope.bond(move || refs[accepted.get()].get()).into();
        if self.common.name.is_none() {
            self.common.name = Some("Progress".into());
        }
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-stepper",
            self.common.theme.label(self.common.size)
        )
        .role(Role::Group)
        .semantics(composite::metadata(Semantics {
            id: Some(root_id),
            ..Default::default()
        }));
        let mut headers = glory::ui::view()
            .role(Role::List)
            .name("Steps")
            .class("sapid-stepper-headers");
        if !self.common.unstyled {
            headers = headers.style(
                Style::new()
                    .display(Display::Flex)
                    .flex_direction(if self.orientation == Orientation::Horizontal {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    })
                    .gap(if self.orientation == Orientation::Horizontal {
                        12.
                    } else {
                        0.
                    })
                    .overflow_x(Overflow::Auto)
                    .width(glory::style::Length::Percent(100.0))
                    .margin(Edges {
                        top: 0.0,
                        bottom: 20.0,
                        left: 0.0,
                        right: 0.0,
                    }),
            );
        }
        let callback = Callback::new(self.change.take());
        let observers = Observers::new(
            self.common
                .handlers
                .remove(&EventKind::Activate)
                .unwrap_or_default(),
        );
        let owner = scope.id();
        let diameter = self.icon_size.unwrap_or_else(|| {
            self.common
                .theme
                .tokens
                .control(self.common.size)
                .min_height
        });
        let radius = self.icon_radius;
        let mut panels = glory::ui::group();
        for (index, mut step) in std::mem::take(&mut self.steps).into_iter().enumerate() {
            let trigger_id = composite::id("stepper", &self.key, "trigger", &step.inner.key)?;
            let panel_id = composite::id("stepper", &self.key, "panel", &step.inner.key)?;
            let description_id =
                composite::id("stepper", &self.key, "description", &step.inner.key)?;
            let explicit = step.status.clone();
            let status = scope.bond(move || {
                explicit.get().unwrap_or(if index < accepted.get() {
                    StepStatus::Completed
                } else {
                    StepStatus::Pending
                })
            });
            let label = step.inner.label.clone();
            let content = scope.bond(move || format!("{}. {}", index + 1, label.get()));
            let loading = step.loading.clone();
            let icon = scope.bond(move || match status.get() {
                _ if loading.get() => String::new(),
                StepStatus::Completed => "✓".to_owned(),
                StepStatus::Error => "!".to_owned(),
                StepStatus::Pending => (index + 1).to_string(),
            });
            let description = step.description;
            let optional = step.optional;
            let caption = scope.bond(move || {
                let description = description.get();
                match (optional, description.is_empty()) {
                    (true, false) => format!("Optional · {description}"),
                    (true, true) => "Optional".to_owned(),
                    (false, false) => description,
                    (false, true) => String::new(),
                }
            });
            let own_enabled = step.inner.enabled.clone();
            let enabled = self.common.enabled.clone();
            let selectable = self.selectable.clone();
            let skip = self.skip.clone();
            let enabled = scope.bond(move || {
                enabled.get()
                    && selectable.get()
                    && own_enabled.get()
                    && (index <= accepted.get().saturating_add(1) || skip.get())
            });
            let selected = scope.bond(move || accepted.get() == index);
            let panel = panel_id.clone();
            let trigger = trigger_id.clone();
            let description = description_id.clone();
            let loading = step.loading.clone();
            let mut button = glory::ui::button()
                .label(icon)
                .name(content)
                .enabled(enabled)
                .class(scope.bond(move || {
                    let part = if loading.get() {
                        "sapid-stepper-loading"
                    } else if status.get() == StepStatus::Completed {
                        "sapid-stepper-completed-icon"
                    } else {
                        "sapid-stepper-icon-content"
                    };
                    format!("sapid-button sapid-stepper-trigger {part}")
                }))
                .semantics(scope.bond(move || {
                    composite::metadata(Semantics {
                        id: Some(trigger.clone()),
                        controls: Some(panel.clone()),
                        described_by: Some(description.clone()),
                        current: selected.get().then_some(Current::Step),
                        ..Default::default()
                    })
                }));
            if let Some(custom) = step.inner.trigger_content.take() {
                let loading = step.loading.clone();
                let show_icon =
                    scope.bond(move || status.get() == StepStatus::Pending && !loading.get());
                button = button
                    .label(scope.bond(move || {
                        if show_icon.get() {
                            String::new()
                        } else {
                            icon.get()
                        }
                    }))
                    .fill(glory::ui::when(show_icon, custom));
            }
            let reference = step.inner.trigger.unwrap_or_else(|| scope.cage(None));
            let weak = scope.downgrade();
            button = button
                .node_ref(reference)
                .on(EventKind::FocusChanged, move |event| {
                    if matches!(event, Event::FocusChanged(true))
                        && let Some(scope) = weak.upgrade()
                        && scope.capabilities().is_ok_and(|c| c.scroll)
                        && let Some(node) = reference.get()
                    {
                        match scope.action(glory::render::Action::ScrollIntoView(node)) {
                            Ok(())
                            | Err(glory::ui::Error::Render(glory::render::Error::Unsupported(_))) =>
                                {}
                            Err(error) => scope.report_error(error),
                        }
                    }
                });
            if step.loading.is_reactive() || step.loading.try_get()? {
                button = button.fill(crate::actions::inline_loader(
                    scope,
                    step.loading.clone(),
                    self.common.theme.accent,
                    crate::LoaderType::Oval,
                    "sapid-button-loader",
                ));
            }
            if !self.common.unstyled {
                let theme = self.common.theme.clone();
                let size = self.common.size;
                button = button.style(scope.bond(move || {
                    let mut style = theme.control(size);
                    style.apply_patch(StylePatch::Width(Some(Length::Px(diameter))));
                    style.apply_patch(StylePatch::Height(Some(Length::Px(diameter))));
                    style.apply_patch(StylePatch::MinWidth(Some(Length::Px(diameter))));
                    style.apply_patch(StylePatch::MinHeight(Some(Length::Px(diameter))));
                    style.apply_patch(StylePatch::Display(Some(Display::InlineFlex)));
                    style.apply_patch(StylePatch::Align(Some(Align::Center)));
                    style.apply_patch(StylePatch::Justify(Some(Justify::Center)));
                    style.apply_patch(StylePatch::Padding(Some(Edges::all(0.0))));
                    style.apply_patch(StylePatch::Radius(Some(radius)));
                    style.apply_patch(StylePatch::Shrink(Some(0.0)));
                    if status.get() == StepStatus::Error {
                        style.apply_patch(StylePatch::Background(Some(theme.danger_soft)));
                        style.apply_patch(StylePatch::Color(Some(theme.danger)));
                        style.apply_patch(StylePatch::BorderColor(Some(theme.danger)));
                    } else if selected.get() {
                        style.apply_patch(StylePatch::Background(Some(theme.accent)));
                        style.apply_patch(StylePatch::Color(Some(theme.on_accent)));
                    } else if status.get() == StepStatus::Completed {
                        style.apply_patch(StylePatch::Background(Some(theme.accent_soft)));
                        style.apply_patch(StylePatch::Color(Some(theme.accent_text)));
                    }
                    style
                }));
            }
            let control = control.clone();
            let callback = callback.clone();
            let observers = observers.clone();
            let own_available = step.inner.enabled.clone();
            let common_available = self.common.enabled.clone();
            let can_select = self.selectable.clone();
            let can_skip = self.skip.clone();
            let weak = scope.downgrade();
            button = button.on(EventKind::Activate, move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    let current = accepted.try_get()?;
                    if !common_available.try_get()?
                        || !own_available.try_get()?
                        || !can_select.try_get()?
                        || (index > current.saturating_add(1) && !can_skip.try_get()?)
                    {
                        return Ok(());
                    }
                    if current != index {
                        control.accept(&index)?;
                        callback.emit(owner, index);
                    }
                    if owner.is_alive() {
                        observers.emit(owner, event);
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                }
            });
            let mut caption = glory::ui::text()
                .content(caption)
                .class("sapid-stepper-description")
                .semantics(composite::metadata(Semantics {
                    id: Some(description_id),
                    ..Default::default()
                }));
            if !self.common.unstyled {
                let theme = self.common.theme.clone();
                caption = caption.style(scope.bond(move || {
                    Style::new().color(if status.get() == StepStatus::Error {
                        theme.danger
                    } else {
                        theme.muted
                    })
                }));
            }
            let mut label = glory::ui::text()
                .content(step.inner.label.clone())
                .class("sapid-stepper-label");
            let mut text_column = glory::ui::view().class("sapid-stepper-text");
            let mut step_view = glory::ui::view()
                .role(Role::ListItem)
                .class("sapid-stepper-step");
            if !self.common.unstyled {
                label = label.style(Style::new().font_weight(600.0));
                text_column = text_column.style(
                    Style::new()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .min_width(glory::style::Length::Px(0.0)),
                );
                step_view = step_view.style(
                    Style::new()
                        .display(Display::Flex)
                        .position(Position::Relative)
                        .gap(12.0)
                        .padding(Edges {
                            bottom: if self.orientation == Orientation::Vertical
                                && index + 1 < count
                            {
                                20.
                            } else {
                                0.
                            },
                            ..Edges::all(0.)
                        })
                        .align(if self.orientation == Orientation::Horizontal {
                            Align::Center
                        } else {
                            Align::Start
                        })
                        .grow(1.0)
                        .shrink(0.),
                );
            }
            text_column = text_column.fill((label, caption));
            step_view = step_view.fill((button, text_column));
            if !self.common.unstyled && index + 1 < count {
                let vertical = self.orientation == Orientation::Vertical;
                let theme = self.common.theme.clone();
                step_view = step_view.fill(
                    glory::ui::view()
                        .class(if vertical {
                            "sapid-stepper-connector sapid-stepper-vertical-connector"
                        } else {
                            "sapid-stepper-connector"
                        })
                        .style(scope.bond(move || {
                            let mut style = if vertical {
                                Style::new()
                                    .position(Position::Absolute)
                                    .left(Length::Px((diameter - 2.) / 2.))
                                    .top(Length::Px(diameter))
                                    .bottom(Length::Px(0.))
                                    .width(Length::Px(2.))
                            } else {
                                Style::new()
                                    .height(Length::Px(2.))
                                    .min_width(Length::Px(16.))
                                    .grow(1.)
                                    .shrink(0.)
                            };
                            style.apply_patch(StylePatch::Background(Some(
                                if status.get() == StepStatus::Completed {
                                    theme.accent
                                } else if status.get() == StepStatus::Error {
                                    theme.danger
                                } else {
                                    theme.border
                                },
                            )));
                            style
                        })),
                );
            }
            headers = headers.fill(step_view);
            panels = panels.fill(StepPanel {
                id: panel_id,
                label: trigger_id,
                open: selected.into(),
                reference: references[index],
                restore: restore.clone(),
                factory: step.inner.factory.take(),
                policy: self.policy,
                unstyled: self.common.unstyled,
            });
        }
        let completed_id = composite::id("stepper", &self.key, "completed", "completed")?;
        let completed_label_id =
            composite::id("stepper", &self.key, "completed-label", "completed")?;
        let id = completed_label_id.clone();
        let mut label = glory::ui::text()
            .content(self.completed_label.clone())
            .class("sapid-stepper-completed-label")
            .semantics(scope.bond(move || {
                composite::metadata(Semantics {
                    id: Some(id.clone()),
                    hidden: false,
                    ..Default::default()
                })
            }));
        // Text itself cannot hide. Keep it in a stable named View shell.
        label = label.style(if self.common.unstyled {
            Style::new()
        } else {
            Style::new().font_weight(600.0)
        });
        root = root.fill((
            headers,
            panels,
            glory::ui::view()
                .semantics(scope.bond(move || {
                    composite::metadata(Semantics {
                        hidden: accepted.get() != count,
                        ..Default::default()
                    })
                }))
                .fill(label),
            StepPanel {
                id: completed_id,
                label: completed_label_id,
                open: scope.bond(move || accepted.get() == count).into(),
                reference: references[count],
                restore,
                factory: self.completed.take(),
                policy: self.policy,
                unstyled: self.common.unstyled,
            },
        ));
        for (kind, mut handlers) in std::mem::take(&mut self.common.handlers) {
            root = root.on(kind, move |event| {
                crate::appearance::observe(&mut handlers, owner, event)
            });
        }
        root.show_in(scope)
    }
}
