//! Named native button actions. Expansion is independent from actual focus.
use glory::render::{Direction, Event, EventKind, Orientation, Role, SemanticId, Semantics};
use glory::style::StylePatch;
use glory::style::{
    Align, BorderStyle, Color, Display, Edges, FlexDirection, Justify, Length, Overflow, Style,
};
use glory::ui::{Children, IntoChildren, Result, Widget};
use glory::{Scope, Vary};

use crate::appearance::{Common, configure, observe};
use crate::state::Value;

macro_rules! action_methods {
    () => {
        pub fn theme(mut self, theme: crate::Theme) -> Self {
            self.common.theme = theme;
            self
        }
        pub fn size(mut self, size: crate::Size) -> Self {
            self.common.size = size;
            self
        }
        pub fn unstyled(mut self) -> Self {
            self.common.unstyled = true;
            self
        }
        pub fn class(mut self, class: impl Into<Vary<String>>) -> Self {
            self.common.class = class.into();
            self
        }
        pub fn style(mut self, style: impl Into<Vary<Style>>) -> Self {
            self.common.style = style.into();
            self
        }
        pub fn enabled(mut self, enabled: impl Into<Vary<bool>>) -> Self {
            self.common.enabled = enabled.into();
            self
        }
        pub fn focus(mut self, focus: glory::render::FocusMode) -> Self {
            self.common.focus = focus;
            self
        }
        pub fn node_ref(mut self, reference: glory::Cage<Option<glory::render::NodeId>>) -> Self {
            self.common.node_ref = Some(reference);
            self
        }
        pub fn on(mut self, kind: EventKind, handler: impl FnMut(Event) + 'static) -> Self {
            self.common
                .handlers
                .entry(kind)
                .or_default()
                .push(Box::new(handler));
            self
        }
        pub fn on_press(mut self, handler: impl FnMut() + 'static) -> Self {
            self.presses.push(Box::new(handler));
            self
        }
    };
}

fn icon_side(size: crate::Size) -> f64 {
    match size {
        crate::Size::ExtraSmall => 18.,
        crate::Size::Small => 22.,
        crate::Size::Medium => 28.,
        crate::Size::Large => 34.,
        crate::Size::ExtraLarge => 44.,
    }
}

fn square(common: &Common, side: f64) -> Style {
    let mut style = common.theme.control(common.size);
    style.apply_patch(StylePatch::Width(Some(Length::Px(side))));
    style.apply_patch(StylePatch::Height(Some(Length::Px(side))));
    style.apply_patch(StylePatch::MinWidth(Some(Length::Px(side))));
    style.apply_patch(StylePatch::MinHeight(Some(Length::Px(side))));
    style.apply_patch(StylePatch::Padding(Some(Edges::all(0.0))));
    style.apply_patch(StylePatch::Display(Some(Display::InlineFlex)));
    style.apply_patch(StylePatch::Align(Some(Align::Center)));
    style.apply_patch(StylePatch::Justify(Some(Justify::Center)));
    style
}

/// Portable icon-action appearances. Explicit style declarations take precedence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionIconVariant {
    #[default]
    Default,
    Filled,
    Light,
    Outline,
    Subtle,
}
impl ActionIconVariant {
    fn class(self) -> &'static str {
        match self {
            Self::Default => "sapid-action-default",
            Self::Filled => "sapid-action-filled",
            Self::Light => "sapid-action-light",
            Self::Outline => "sapid-action-outline",
            Self::Subtle => "sapid-action-subtle",
        }
    }
}
fn validate_name(name: &str) -> Result {
    if name.trim().is_empty() {
        return Err(glory::render::Error::InvalidProps(
            "icon actions require a nonempty accessible name",
        )
        .into());
    }
    Ok(())
}

/// A square native Button with an explicit accessible name and caller icon slot.
/// The icon is display content; nested interactive children are rejected by Glory.
type ActionLoaderFn = fn(&Scope, Vary<bool>, Color, crate::LoaderType, &'static str) -> Children;

fn build_action_loader(
    scope: &Scope,
    active: Vary<bool>,
    color: Color,
    kind: crate::LoaderType,
    class: &'static str,
) -> Children {
    inline_loader(scope, active, color, kind, class).into_children()
}

pub struct ActionIcon {
    common: Common,
    action_name: String,
    loader_type: crate::LoaderType,
    icon: Option<Children>,
    class: &'static str,
    variant: ActionIconVariant,
    auto_contrast: Option<crate::appearance::ContrastFn>,
    presses: Vec<Box<dyn FnMut()>>,
    loading: Option<(Vary<bool>, ActionLoaderFn)>,
}
pub fn action_icon(name: impl Into<String>) -> ActionIcon {
    ActionIcon {
        common: Common::default(),
        action_name: name.into(),
        loader_type: crate::LoaderType::Oval,
        icon: None,
        class: "sapid-action-icon",
        variant: ActionIconVariant::Default,
        auto_contrast: None,
        presses: Vec::new(),
        loading: None,
    }
}
// Button content permits semantic Groups but not layout Views. Keep this one
// boxless group live so loading never rebuilds a caller's decorative widget.
struct ActionIconContent {
    content: Option<Children>,
    loading: Vary<bool>,
}
impl Widget for ActionIconContent {
    fn build(&mut self, scope: &Scope) -> Result {
        let initial = self.loading.try_get()?;
        let group = scope.create(glory::render::Descriptor::new(glory::render::Props::Group))?;
        let child = scope.child_in(group)?;
        let content = glory::ui::fragment(self.content.take().ok_or(glory::ui::Error::Gone)?)
            .mount(&child)?;
        if initial {
            content.suspend()?;
        }
        scope.retain(child)?;
        let source = self.loading.clone();
        let weak = scope.downgrade();
        let mut previous = initial;
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let next = source.try_get()?;
                if next != previous {
                    if next {
                        content.suspend()?;
                    } else {
                        content.place_before(None)?;
                    }
                    previous = next;
                }
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        Ok(())
    }
}
impl ActionIcon {
    pub fn loader_type(mut self, kind: crate::LoaderType) -> Self {
        self.loader_type = kind;
        self
    }
    action_methods!();
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.loading = Some((value.into(), build_action_loader));
        self
    }
    /// Resolve a readable foreground over the final background of an enabled,
    /// styled action. An explicitly styled foreground takes precedence.
    pub fn auto_contrast(mut self, value: bool) -> Self {
        self.auto_contrast = value.then_some(crate::Theme::contrasting_foreground);
        self
    }
    pub fn variant(mut self, variant: ActionIconVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.action_name = name.into();
        self
    }
    pub fn icon(mut self, icon: impl IntoChildren) -> Self {
        self.icon = Some(icon.into_children());
        self
    }
}
impl Widget for ActionIcon {
    fn build(&mut self, scope: &Scope) -> Result {
        validate_name(&self.action_name)?;
        let icon = self.icon.take().ok_or(glory::render::Error::InvalidProps(
            "action icon requires icon content",
        ))?;
        let has_loading = self
            .loading
            .as_ref()
            .map(|(value, _)| Ok::<_, glory::ui::Error>(value.is_reactive() || value.try_get()?))
            .transpose()?
            .unwrap_or(false);
        if let Some((loading, _)) = &self.loading
            && has_loading
        {
            let enabled = self.common.enabled.clone();
            let loading = loading.clone();
            self.common.enabled = scope.bond(move || enabled.get() && !loading.get()).into();
        }
        let mut base = square(&self.common, icon_side(self.common.size));
        let theme = self.common.theme.clone();
        match self.variant {
            ActionIconVariant::Default => {}
            ActionIconVariant::Filled => {
                base.apply_patch(StylePatch::Background(Some(theme.accent)));
                base.apply_patch(StylePatch::Color(Some(theme.on_accent)));
                base.apply_patch(StylePatch::BorderColor(Some(theme.accent)));
            }
            ActionIconVariant::Light | ActionIconVariant::Subtle => {
                base.apply_patch(StylePatch::Background(Some(
                    if self.variant == ActionIconVariant::Light {
                        theme.accent_soft
                    } else {
                        Color(0, 0, 0, 0)
                    },
                )));
                base.apply_patch(StylePatch::Color(Some(
                    if self.variant == ActionIconVariant::Subtle {
                        theme.muted
                    } else {
                        theme.accent_text
                    },
                )));
                base.apply_patch(StylePatch::BorderColor(Some(Color(0, 0, 0, 0))));
            }
            ActionIconVariant::Outline => {
                base.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
                base.apply_patch(StylePatch::Color(Some(theme.accent_text)));
                base.apply_patch(StylePatch::BorderColor(Some(theme.accent)));
            }
        }
        let own_style = self.common.style.clone();
        let enabled = self.common.enabled.clone();
        let plain = self.common.unstyled;
        let auto_contrast = self.auto_contrast;
        let state_style = move || {
            let mut base = if plain { Style::new() } else { base.clone() };
            if !plain && !enabled.get() {
                base.apply_patch(StylePatch::Background(Some(theme.disabled)));
                base.apply_patch(StylePatch::Color(Some(theme.disabled_text)));
                base.apply_patch(StylePatch::BorderColor(Some(theme.border)));
            }
            crate::appearance::action_style(
                &theme,
                base,
                own_style.get(),
                (!plain && enabled.get()).then_some(auto_contrast).flatten(),
            )
        };
        self.common.style = if self.common.enabled.is_reactive() || self.common.style.is_reactive()
        {
            scope.bond(state_style).into()
        } else {
            state_style().into()
        };
        let class = format!("{} {}", self.class, self.variant.class());
        let mut button = configure!(
            self.common,
            glory::ui::button(),
            scope,
            &class,
            Style::new()
        )
        .name(self.action_name.clone())
        .enabled(self.common.enabled.clone());
        button = if let Some((loading, build_loader)) = &self.loading
            && has_loading
        {
            let busy = loading.clone();
            let loader_color = self.common.theme.accent;
            button
                .semantics(scope.bond(move || {
                    Some(Box::new(Semantics {
                        busy: Some(busy.get()),
                        ..Default::default()
                    }))
                }))
                .fill(ActionIconContent {
                    content: Some(icon),
                    loading: loading.clone(),
                })
                .fill(build_loader(
                    scope,
                    loading.clone(),
                    loader_color,
                    self.loader_type,
                    "sapid-action-icon-loader",
                ))
        } else {
            button.fill(icon)
        };
        let owner = scope.id();
        let mut presses = std::mem::take(&mut self.presses);
        let mut observers = self
            .common
            .handlers
            .remove(&EventKind::Activate)
            .unwrap_or_default();
        if !presses.is_empty() || !observers.is_empty() {
            let active = self.common.enabled.clone();
            let weak = scope.downgrade();
            button = button.on(EventKind::Activate, move |event| {
                if !owner.is_alive() {
                    return;
                }
                match active.try_get() {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(error) => {
                        if let Some(scope) = weak.upgrade() {
                            scope.report_error(error);
                        }
                        return;
                    }
                }
                for press in &mut presses {
                    if !owner.is_alive() {
                        return;
                    }
                    press();
                }
                observe(&mut observers, owner, event);
            });
        }
        for (kind, mut handlers) in std::mem::take(&mut self.common.handlers) {
            button = button.on(kind, move |event| observe(&mut handlers, owner, event));
        }
        button.show_in(scope)
    }
}

/// A named close action, reusing the same native activation/disabled behavior.
pub struct CloseButton {
    inner: ActionIcon,
    custom_icon: bool,
}
pub fn close_button() -> CloseButton {
    let mut inner = action_icon("Close").variant(ActionIconVariant::Subtle);
    inner.class = "sapid-action-icon sapid-close-button";
    CloseButton {
        inner,
        custom_icon: false,
    }
}
impl CloseButton {
    pub fn loading(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.inner = self.inner.loading(value);
        self
    }
    /// Replace the decorative close glyph while retaining the named action.
    pub fn icon(mut self, icon: impl IntoChildren) -> Self {
        self.inner = self.inner.icon(icon);
        self.custom_icon = true;
        self
    }
    pub fn variant(mut self, variant: ActionIconVariant) -> Self {
        self.inner = self.inner.variant(variant);
        self
    }
    pub fn theme(mut self, theme: crate::Theme) -> Self {
        self.inner = self.inner.theme(theme);
        self
    }
    pub fn size(mut self, size: crate::Size) -> Self {
        self.inner = self.inner.size(size);
        self
    }
    pub fn unstyled(mut self) -> Self {
        self.inner = self.inner.unstyled();
        self
    }
    pub fn class(mut self, class: impl Into<Vary<String>>) -> Self {
        self.inner = self.inner.class(class);
        self
    }
    pub fn style(mut self, style: impl Into<Vary<Style>>) -> Self {
        self.inner = self.inner.style(style);
        self
    }
    pub fn enabled(mut self, enabled: impl Into<Vary<bool>>) -> Self {
        self.inner = self.inner.enabled(enabled);
        self
    }
    pub fn focus(mut self, focus: glory::render::FocusMode) -> Self {
        self.inner = self.inner.focus(focus);
        self
    }
    pub fn node_ref(mut self, reference: glory::Cage<Option<glory::render::NodeId>>) -> Self {
        self.inner = self.inner.node_ref(reference);
        self
    }
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.inner = self.inner.name(name);
        self
    }
    pub fn on(mut self, kind: EventKind, handler: impl FnMut(Event) + 'static) -> Self {
        self.inner = self.inner.on(kind, handler);
        self
    }
    pub fn on_press(mut self, handler: impl FnMut() + 'static) -> Self {
        self.inner = self.inner.on_press(handler);
        self
    }
}
impl Widget for CloseButton {
    fn build(&mut self, scope: &Scope) -> Result {
        if !self.custom_icon {
            let side = icon_side(self.inner.common.size) * 0.70;
            let enabled = self.inner.common.enabled.clone();
            let theme = self.inner.common.theme.clone();
            let variant = self.inner.variant;
            self.inner.icon = Some(
                glory::ui::graphic()
                    .class("sapid-close-button-icon")
                    .drawing(scope.bond(move || {
                        crate::Icon::Close.drawing(if !enabled.get() {
                            theme.disabled_text
                        } else if variant == ActionIconVariant::Filled {
                            theme.on_accent
                        } else {
                            theme.muted
                        })
                    }))
                    .style(
                        Style::new()
                            .width(Length::Px(side))
                            .height(Length::Px(side))
                            .pointer_events(glory::style::PointerEvents::None),
                    )
                    .into_children(),
            );
        }
        self.inner.build(scope)
    }
}

pub(crate) fn inline_loader(
    scope: &Scope,
    loading: Vary<bool>,
    color: Color,
    kind: crate::LoaderType,
    class: &'static str,
) -> glory::ui::Graphic {
    let animated = loading.clone();
    glory::ui::graphic()
        .class(class)
        .drawing(scope.bond(move || {
            use glory::render::{
                GraphicAnimation, GraphicPoint as P, PathCommand as Path, StrokeCap,
            };
            let mut drawing = crate::progress::spinner_arc(16., 2., color);
            let motion = if kind == crate::LoaderType::Oval {
                GraphicAnimation::Rotate {
                    period_millis: 1000,
                }
            } else {
                let (top, bottom) = if kind == crate::LoaderType::Dots {
                    (7.99, 8.01)
                } else {
                    (3., 13.)
                };
                drawing.commands = [3., 8., 13.]
                    .into_iter()
                    .flat_map(|x| [Path::Move(P::new(x, top)), Path::Line(P::new(x, bottom))])
                    .collect();
                if let Some(stroke) = &mut drawing.stroke {
                    stroke.width = 3.1;
                    stroke.cap = StrokeCap::Round;
                }
                GraphicAnimation::Pulse {
                    period_millis: 1000,
                    phase_millis: 0,
                }
            };
            drawing.animation = animated.get().then_some(motion);
            drawing
        }))
        .style(scope.bond(move || {
            Style::new()
                .display(if loading.get() {
                    Display::Block
                } else {
                    Display::None
                })
                .width(Length::Px(16.))
                .height(Length::Px(16.))
                .pointer_events(glory::style::PointerEvents::None)
        }))
}

/// A named disclosure button. It controls only expanded state: panel ownership,
/// navigation and actual focus remain with the application.
pub struct Burger {
    common: Common,
    open: Value<bool>,
    on_change: Option<Box<dyn FnMut(bool)>>,
    open_name: Vary<String>,
    close_name: Vary<String>,
    animated: Vary<bool>,
    duration_millis: u16,
    line_size: Option<Vary<f64>>,
    controls: Option<SemanticId>,
    presses: Vec<Box<dyn FnMut()>>,
}
pub fn burger() -> Burger {
    Burger {
        common: Common::default(),
        open: Value::default(),
        on_change: None,
        open_name: "Open navigation".into(),
        close_name: "Close navigation".into(),
        animated: true.into(),
        duration_millis: 180,
        line_size: None,
        controls: None,
        presses: Vec::new(),
    }
}
impl Burger {
    /// Stroke thickness in the icon's 24-unit drawing coordinate system.
    pub fn line_size(mut self, value: impl Into<Vary<f64>>) -> Self {
        self.line_size = Some(value.into());
        self
    }
    pub fn animated(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.animated = value.into();
        self
    }
    pub fn duration_millis(mut self, value: u16) -> Self {
        self.duration_millis = value;
        self
    }
    action_methods!();
    pub fn open(mut self, source: impl Into<Vary<bool>>) -> Self {
        self.open.source = Some(source.into());
        self
    }
    pub fn default_open(mut self, open: bool) -> Self {
        self.open.default = open;
        self
    }
    pub fn on_open_change(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.on_change = Some(Box::new(callback));
        self
    }
    /// Accessible names for the closed and open states. Reactive sources can
    /// update localization without replacing the button or its expanded state.
    pub fn labels(mut self, open: impl Into<Vary<String>>, close: impl Into<Vary<String>>) -> Self {
        self.open_name = open.into();
        self.close_name = close.into();
        self
    }
    pub fn controls(mut self, target: SemanticId) -> Self {
        self.controls = Some(target);
        self
    }
}
impl Widget for Burger {
    fn build(&mut self, scope: &Scope) -> Result {
        let open_name =
            crate::composite::validated(scope, &self.open_name, |name| validate_name(name))?;
        let close_name =
            crate::composite::validated(scope, &self.close_name, |name| validate_name(name))?;
        glory::render::GraphicTransition {
            duration_millis: self.duration_millis,
        }
        .validate()?;
        let control = std::mem::take(&mut self.open).mount(scope);
        let open = control.source.clone();
        let target = self.controls.clone();
        let semantics = scope.bond(move || {
            Some(Box::new(Semantics {
                expanded: Some(open.get()),
                pressed: Some(open.get()),
                controls: target.clone(),
                ..Default::default()
            }))
        });
        let open = control.source.clone();
        let name = scope.bond(move || {
            if open.get() {
                close_name.get()
            } else {
                open_name.get()
            }
        });
        let open = control.source.clone();
        let animated = self.animated.clone();
        let duration_millis = self.duration_millis;
        let theme = self.common.theme.clone();
        let unstyled = self.common.unstyled;
        let enabled = self.common.enabled.clone();
        let own_style = self.common.style.clone();
        let icon_side = match self.common.size {
            crate::Size::ExtraSmall => 12.,
            crate::Size::Small => 18.,
            crate::Size::Medium => 24.,
            crate::Size::Large => 34.,
            crate::Size::ExtraLarge => 42.,
        };
        let mut base = square(&self.common, icon_side + 10.)
            .display(Display::InlineFlex)
            .padding(Edges::all(4.0));
        base.apply_patch(StylePatch::Align(Some(glory::style::Align::Center)));
        base.apply_patch(StylePatch::Justify(Some(glory::style::Justify::Center)));
        base.apply_patch(StylePatch::BorderWidth(Some(Edges::all(0.))));
        base.apply_patch(StylePatch::Background(Some(glory::style::Color(
            0, 0, 0, 0,
        ))));
        self.common.style = scope
            .bond(move || {
                let mut style = if unstyled { Style::new() } else { base.clone() };
                if !unstyled && !enabled.get() {
                    style.apply_patch(StylePatch::Background(Some(theme.disabled)));
                    style.apply_patch(StylePatch::Color(Some(theme.disabled_text)));
                    style.apply_patch(StylePatch::BorderColor(Some(theme.border)));
                }
                crate::appearance::merge(style, own_style.get())
            })
            .into();
        let style = self.common.style.clone();
        let fallback = self.common.theme.foreground;
        let line_size = crate::composite::validated(
            scope,
            &self.line_size.take().unwrap_or_else(|| 2.0.into()),
            |width| {
                if width.is_finite() && (0.5..=10.).contains(width) {
                    Ok(())
                } else {
                    Err(
                        glory::render::Error::InvalidProps("burger stroke width outside 0.5..=10")
                            .into(),
                    )
                }
            },
        )?;
        let drawing = scope.bond(move || {
            use glory::render::{GraphicPoint as P, PathCommand as C};
            let coordinates = if open.get() {
                [(5., 5., 19., 19.), (12., 12., 12., 12.), (5., 19., 19., 5.)]
            } else {
                [(1., 5., 23., 5.), (1., 12., 23., 12.), (1., 19., 23., 19.)]
            };
            glory::render::GraphicProps {
                commands: coordinates
                    .into_iter()
                    .flat_map(|(x, y, a, b)| [C::Move(P::new(x, y)), C::Line(P::new(a, b))])
                    .collect(),
                stroke: Some(glory::render::GraphicStroke {
                    color: style.get().get_color().unwrap_or(fallback),
                    width: line_size.get(),
                    cap: glory::render::StrokeCap::Round,
                }),
                transition: animated
                    .get()
                    .then_some(glory::render::GraphicTransition { duration_millis }),
                ..Default::default()
            }
        });
        let mut button = configure!(
            self.common,
            glory::ui::button(),
            scope,
            "sapid-burger",
            Style::new()
        )
        .enabled(self.common.enabled.clone())
        .semantics(semantics)
        .name(name)
        .label("")
        .fill(
            glory::ui::graphic()
                .class("sapid-burger-graphic")
                .drawing(drawing)
                .style(
                    Style::new()
                        .width(Length::Px(icon_side))
                        .height(Length::Px(icon_side)),
                ),
        );
        let weak = scope.downgrade();
        let owner = scope.id();
        let mut callback = self.on_change.take();
        let mut presses = std::mem::take(&mut self.presses);
        let mut observers = self
            .common
            .handlers
            .remove(&EventKind::Activate)
            .unwrap_or_default();
        button = button.on(EventKind::Activate, move |event| {
            let Some(scope) = weak.upgrade() else { return };
            let result = (|| -> Result {
                let next = !control.source.try_get()?;
                control.accept(&next)?;
                if let Some(callback) = &mut callback {
                    callback(next);
                }
                for press in &mut presses {
                    if !owner.is_alive() {
                        return Ok(());
                    }
                    press();
                }
                observe(&mut observers, owner, event);
                Ok(())
            })();
            if let Err(error) = result {
                scope.report_error(error);
            }
        });
        for (kind, mut handlers) in std::mem::take(&mut self.common.handlers) {
            button = button.on(kind, move |event| observe(&mut handlers, owner, event));
        }
        button.show_in(scope)
    }
}

/// Connected native buttons. Toolbar mode opts into a shared roving Tab entry.
pub struct ButtonGroup {
    common: Common,
    buttons: Vec<crate::Button>,
    orientation: Orientation,
    joined: bool,
    toolbar: bool,
    looping: bool,
    direction: Direction,
}
pub fn button_group() -> ButtonGroup {
    ButtonGroup {
        common: Common::default(),
        buttons: Vec::new(),
        orientation: Orientation::Horizontal,
        joined: true,
        toolbar: false,
        looping: true,
        direction: Direction::Ltr,
    }
}
impl ButtonGroup {
    pub fn toolbar(mut self, enabled: bool) -> Self {
        self.toolbar = enabled;
        self
    }
    pub fn loop_focus(mut self, enabled: bool) -> Self {
        self.looping = enabled;
        self
    }
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }
    pub fn theme(mut self, theme: crate::Theme) -> Self {
        self.common.theme = theme;
        self
    }
    pub fn size(mut self, size: crate::Size) -> Self {
        self.common.size = size;
        self
    }
    pub fn unstyled(mut self) -> Self {
        self.common.unstyled = true;
        self
    }
    pub fn class(mut self, class: impl Into<Vary<String>>) -> Self {
        self.common.class = class.into();
        self
    }
    pub fn style(mut self, style: impl Into<Vary<Style>>) -> Self {
        self.common.style = style.into();
        self
    }
    pub fn enabled(mut self, enabled: impl Into<Vary<bool>>) -> Self {
        self.common.enabled = enabled.into();
        self
    }
    pub fn node_ref(mut self, reference: glory::Cage<Option<glory::render::NodeId>>) -> Self {
        self.common.node_ref = Some(reference);
        self
    }
    pub fn name(mut self, name: impl Into<Vary<String>>) -> Self {
        self.common.name = Some(name.into());
        self
    }
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }
    pub fn joined(mut self, joined: bool) -> Self {
        self.joined = joined;
        self
    }
    pub fn button(mut self, button: crate::Button) -> Self {
        crate::document::extend_bounded(&mut self.buttons, std::iter::once(button), 128);
        self
    }
    pub fn buttons(mut self, buttons: impl IntoIterator<Item = crate::Button>) -> Self {
        crate::document::extend_bounded(&mut self.buttons, buttons, 128);
        self
    }
}
impl Widget for ButtonGroup {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.buttons.is_empty() || self.buttons.len() > 128 {
            return Err(glory::render::Error::InvalidProps(
                "button group requires 1..=128 buttons",
            )
            .into());
        }
        let mut base = Style::new()
            .display(Display::Flex)
            .flex_direction(match self.orientation {
                Orientation::Horizontal => FlexDirection::Row,
                Orientation::Vertical => FlexDirection::Column,
            })
            .gap(if self.joined { 0.0 } else { 8.0 });
        if self.joined {
            base.apply_patch(StylePatch::BorderWidth(Some(Edges::all(1.0))));
            base.apply_patch(StylePatch::BorderStyle(Some(BorderStyle::Solid)));
            base.apply_patch(StylePatch::BorderColor(Some(self.common.theme.border)));
            base.apply_patch(StylePatch::Radius(Some(self.common.theme.radius)));
            base.apply_patch(StylePatch::OverflowX(Some(Overflow::Hidden)));
            base.apply_patch(StylePatch::OverflowY(Some(Overflow::Hidden)));
        }
        let structural = Style::new()
            .display(Display::Flex)
            .flex_direction(match self.orientation {
                Orientation::Horizontal => FlexDirection::Row,
                Orientation::Vertical => FlexDirection::Column,
            })
            .gap(if self.joined { 0.0 } else { 8.0 });
        let own_style = self.common.style.clone();
        self.common.style = if own_style.is_reactive() {
            scope
                .bond(move || crate::appearance::merge(structural.clone(), own_style.get()))
                .into()
        } else {
            crate::appearance::merge(structural, own_style.get()).into()
        };
        let count = self.buttons.len();
        let navigation = if self.toolbar {
            let collection = crate::Collection::new(
                scope,
                crate::CollectionLimits {
                    items: 128,
                    label_bytes: 1,
                },
            )?;
            let roving = crate::RovingFocus::new(scope, collection.clone(), self.looping)?;
            Some((collection, roving))
        } else {
            None
        };
        let mut buttons = Vec::with_capacity(count);
        for (index, button) in self.buttons.drain(..).enumerate() {
            let layout = if self.joined {
                let separator = if index + 1 == count { 0.0 } else { 1.0 };
                Style::new()
                    .radius(0.0)
                    .border_width(match self.orientation {
                        Orientation::Horizontal => Edges {
                            top: 0.0,
                            bottom: 0.0,
                            left: 0.0,
                            right: separator,
                        },
                        Orientation::Vertical => Edges {
                            top: 0.0,
                            bottom: separator,
                            left: 0.0,
                            right: 0.0,
                        },
                    })
            } else {
                Style::new()
            };
            let button = button.in_group(
                scope,
                self.common.theme.clone(),
                self.common.size,
                self.common.enabled.clone(),
                self.common.unstyled,
                layout,
            );
            buttons.push(if let Some((collection, roving)) = &navigation {
                button.in_toolbar(
                    scope,
                    collection.clone(),
                    roving.clone(),
                    format!("action-{index}"),
                )?
            } else {
                button
            });
        }
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-button-group",
            base
        )
        .role(if self.toolbar {
            Role::Toolbar
        } else {
            Role::Group
        })
        .fill(buttons);
        if let Some((_, roving)) = navigation {
            root = root.semantics(Some(Box::new(Semantics {
                navigation: Some(self.orientation),
                navigation_direction: self.direction,
                ..Default::default()
            })));
            let live = roving.clone();
            let weak = scope.downgrade();
            root = root.on(EventKind::Navigate, move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    if let Event::Navigate { from, command } = event
                        && let Some(next) = live.destination(from, command)?
                    {
                        crate::composite::focus_node(&scope, Some(next.node))?;
                        live.accept(&next)?;
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                }
            });
            root.show_in(scope)?;
            roving.repair(None)?;
            let weak = scope.downgrade();
            scope.effect(move || {
                let Some(scope) = weak.upgrade() else { return };
                if let Err(error) = roving.repair(None) {
                    scope.report_error(error);
                }
            });
            Ok(())
        } else {
            root.show_in(scope)
        }
    }
}

impl Default for CloseButton {
    fn default() -> Self {
        close_button()
    }
}

impl Default for Burger {
    fn default() -> Self {
        burger()
    }
}

impl Default for ButtonGroup {
    fn default() -> Self {
        button_group()
    }
}
