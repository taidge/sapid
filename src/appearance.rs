use glory::core::Vary;
use glory::render::{Event, EventKind, FocusMode, NodeId};
use glory::style::Style;
use glory::{Cage, Scope};

use crate::{Size, Theme};

pub(crate) type EventHandlers = Vec<Box<dyn FnMut(Event)>>;
pub(crate) type ContrastFn =
    fn(&crate::Theme, glory::style::Color, glory::style::Color) -> glory::style::Color;

#[derive(Default)]
pub(crate) struct Handlers(Vec<(EventKind, EventHandlers)>);

pub(crate) struct HandlerEntry<'a> {
    entries: &'a mut Vec<(EventKind, EventHandlers)>,
    kind: EventKind,
}

impl<'a> HandlerEntry<'a> {
    pub fn or_default(self) -> &'a mut EventHandlers {
        if let Some(index) = self.entries.iter().position(|(k, _)| *k == self.kind) {
            return &mut self.entries[index].1;
        }
        self.entries.push((self.kind, Vec::new()));
        &mut self.entries.last_mut().expect("pushed entry").1
    }
}

impl Handlers {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    pub fn entry(&mut self, kind: EventKind) -> HandlerEntry<'_> {
        HandlerEntry {
            entries: &mut self.0,
            kind,
        }
    }

    pub fn remove(&mut self, kind: &EventKind) -> Option<EventHandlers> {
        let index = self.0.iter().position(|(k, _)| k == kind)?;
        Some(self.0.remove(index).1)
    }

    pub fn insert(&mut self, kind: EventKind, handlers: EventHandlers) {
        if let Some(index) = self.0.iter().position(|(k, _)| *k == kind) {
            self.0[index].1 = handlers;
        } else {
            self.0.push((kind, handlers));
        }
    }

    pub fn contains_key(&self, kind: &EventKind) -> bool {
        self.0.iter().any(|(k, _)| k == kind)
    }
}

impl IntoIterator for Handlers {
    type Item = (EventKind, EventHandlers);
    type IntoIter = std::vec::IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

pub(crate) struct Common {
    pub theme: Theme,
    pub size: Size,
    pub unstyled: bool,
    pub class: Vary<String>,
    pub style: Vary<Style>,
    pub name: Option<Vary<String>>,
    pub enabled: Vary<bool>,
    pub focus: FocusMode,
    pub node_ref: Option<Cage<Option<NodeId>>>,
    pub handlers: Handlers,
}

impl Default for Common {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            size: Size::default(),
            unstyled: false,
            class: "".into(),
            style: Style::new().into(),
            name: None,
            enabled: true.into(),
            focus: FocusMode::Auto,
            node_ref: None,
            handlers: Handlers::new(),
        }
    }
}

impl Common {
    pub fn classes(&self, scope: &Scope, class: &str) -> Vary<String> {
        let unstyled = if self.unstyled { " sapid-unstyled" } else { "" };
        let size = self.size.class();
        let theme = self.theme.class();
        let mut prefix =
            String::with_capacity(class.len() + size.len() + theme.len() + unstyled.len() + 2);
        prefix.push_str(class);
        prefix.push(' ');
        prefix.push_str(size);
        prefix.push(' ');
        prefix.push_str(&theme);
        prefix.push_str(unstyled);
        let classes = self.class.clone();
        let class_value = move || {
            let extra = classes.get();
            if extra.is_empty() {
                prefix.clone()
            } else {
                let mut value = String::with_capacity(prefix.len() + 1 + extra.len());
                value.push_str(&prefix);
                value.push(' ');
                value.push_str(&extra);
                value
            }
        };
        if self.class.is_reactive() {
            scope.bond(class_value).into()
        } else {
            class_value().into()
        }
    }
    pub fn appearance(
        &self,
        scope: &Scope,
        class: &str,
        base: Style,
    ) -> (Vary<String>, Vary<Style>) {
        let classes = self.classes(scope, class);
        let base = if self.unstyled { Style::new() } else { base };
        let custom = self.style.clone();
        let style_value = move || merge(base.clone(), custom.get());
        let styles = if self.style.is_reactive() {
            scope.bond(style_value).into()
        } else {
            style_value().into()
        };
        (classes, styles)
    }
}

pub(crate) fn action_style(
    theme: &crate::Theme,
    base: Style,
    overrides: Style,
    contrast: Option<ContrastFn>,
) -> Style {
    let explicit_color = overrides.color.is_some();
    let mut style = merge(base, overrides);
    if !explicit_color && let (Some(contrast), Some(background)) = (contrast, style.background) {
        style.color = Some(contrast(
            theme,
            background,
            style.color.unwrap_or(theme.foreground),
        ));
    }
    style
}

// Keep every optional declaration independent; absent overrides preserve tokens.
// The exhaustive destructure makes new Glory Style fields a compile-time review.
pub(crate) fn merge(mut base: Style, overrides: Style) -> Style {
    macro_rules! fields {
        ($($field:ident),+ $(,)?) => {
            let Style { $($field),+ } = overrides;
            $(if $field.is_some() { base.$field = $field; })+
        };
    }
    fields!(
        position,
        top,
        left,
        right,
        bottom,
        display,
        grid_columns,
        grid_rows,
        grid_column,
        grid_row,
        aspect_ratio,
        object_fit,
        pointer_events,
        flex_direction,
        flex_wrap,
        width,
        height,
        min_width,
        min_height,
        max_width,
        max_height,
        gap,
        padding,
        margin,
        grow,
        shrink,
        align,
        justify,
        overflow_x,
        overflow_y,
        scroll_anchor,
        color,
        background,
        background_image,
        text_gradient,
        font_size,
        line_height,
        letter_spacing,
        font_family,
        font_weight,
        white_space,
        text_overflow,
        line_clamp,
        field_sizing,
        border_width,
        border_color,
        border_style,
        radius,
        opacity,
        box_shadow,
        caption_side,
    );
    base
}

/// Shared configuration remains available on the concrete public builders.
macro_rules! common_methods {
    () => {
        pub fn theme(mut self, theme: $crate::Theme) -> Self {
            self.common.theme = theme;
            self
        }
        pub fn size(mut self, size: $crate::Size) -> Self {
            self.common.size = size;
            self
        }
        /// Remove theme declarations; explicit style overrides still apply.
        pub fn unstyled(mut self) -> Self {
            self.common.unstyled = true;
            self
        }
        /// Set user classes, appended to the widget's own classes.
        pub fn class(mut self, value: impl Into<glory::Vary<String>>) -> Self {
            self.common.class = value.into();
            self
        }
        /// Override supplied declarations, preserving unspecified theme tokens.
        pub fn style(mut self, value: impl Into<glory::Vary<glory::style::Style>>) -> Self {
            self.common.style = value.into();
            self
        }
        pub fn name(mut self, value: impl Into<glory::Vary<String>>) -> Self {
            self.common.name = Some(value.into());
            self
        }
        pub fn enabled(mut self, value: impl Into<glory::Vary<bool>>) -> Self {
            self.common.enabled = value.into();
            self
        }
        pub fn focus(mut self, value: glory::render::FocusMode) -> Self {
            self.common.focus = value;
            self
        }
        pub fn node_ref(mut self, value: glory::Cage<Option<glory::render::NodeId>>) -> Self {
            self.common.node_ref = Some(value);
            self
        }
        /// Append an observer; internal behavior runs first. Repeated observers
        /// for the same kind run in registration order while the Owner is live.
        pub fn on(
            mut self,
            kind: glory::render::EventKind,
            handler: impl FnMut(glory::render::Event) + 'static,
        ) -> Self {
            self.common
                .handlers
                .entry(kind)
                .or_default()
                .push(Box::new(handler));
            self
        }
    };
}
pub(crate) use common_methods;

macro_rules! configure {
    ($common:expr, $widget:expr, $scope:expr, $class:expr, $base:expr) => {{
        let (classes, style) = $common.appearance($scope, $class, $base);
        let mut widget = $widget.class(classes).style(style).focus($common.focus);
        if let Some(name) = $common.name.take() {
            widget = widget.name(name);
        }
        if let Some(reference) = $common.node_ref {
            widget = widget.node_ref(reference);
        }
        widget
    }};
}
pub(crate) use configure;

pub(crate) fn observe(
    handlers: &mut [Box<dyn FnMut(Event)>],
    owner: glory::core::InstanceId,
    event: Event,
) {
    for handler in handlers {
        if !owner.is_alive() {
            break;
        }
        handler(event.clone());
    }
}
