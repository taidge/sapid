use glory::core::Vary;
use glory::render::{Event, EventKind, FocusMode, NodeId};
use glory::style::Style;
use glory::style::{Property, StylePatch};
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
        let styles = if self.style.is_reactive() {
            let custom = self.style.clone();
            scope.bond(move || merge(base.clone(), custom.get())).into()
        } else {
            merge(base, self.style.get()).into()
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
    let explicit_color = overrides.get_color().is_some();
    let mut style = merge(base, overrides);
    if !explicit_color
        && let (Some(contrast), Some(background)) = (contrast, style.get_background())
    {
        style.apply_patch(StylePatch::Color(Some(contrast(
            theme,
            background,
            style.get_color().unwrap_or(theme.foreground),
        ))));
    }
    style
}

// Apply explicit overrides independently, preserving unspecified theme declarations.
pub(crate) fn merge(mut base: Style, overrides: Style) -> Style {
    if base.is_empty() {
        return overrides;
    }
    base.apply_patches(overrides.properties().map(|property| match property {
        Property::Position => StylePatch::Position(overrides.get_position()),
        Property::Top => StylePatch::Top(overrides.get_top()),
        Property::Left => StylePatch::Left(overrides.get_left()),
        Property::Right => StylePatch::Right(overrides.get_right()),
        Property::Bottom => StylePatch::Bottom(overrides.get_bottom()),
        Property::Display => StylePatch::Display(overrides.get_display()),
        Property::GridColumns => StylePatch::GridColumns(overrides.get_grid_columns().cloned()),
        Property::GridRows => StylePatch::GridRows(overrides.get_grid_rows().cloned()),
        Property::GridColumn => StylePatch::GridColumn(overrides.get_grid_column()),
        Property::GridRow => StylePatch::GridRow(overrides.get_grid_row()),
        Property::AspectRatio => StylePatch::AspectRatio(overrides.get_aspect_ratio()),
        Property::ObjectFit => StylePatch::ObjectFit(overrides.get_object_fit()),
        Property::PointerEvents => StylePatch::PointerEvents(overrides.get_pointer_events()),
        Property::Direction => StylePatch::FlexDirection(overrides.get_flex_direction()),
        Property::FlexWrap => StylePatch::FlexWrap(overrides.get_flex_wrap()),
        Property::Width => StylePatch::Width(overrides.get_width()),
        Property::Height => StylePatch::Height(overrides.get_height()),
        Property::MinWidth => StylePatch::MinWidth(overrides.get_min_width()),
        Property::MinHeight => StylePatch::MinHeight(overrides.get_min_height()),
        Property::MaxWidth => StylePatch::MaxWidth(overrides.get_max_width()),
        Property::MaxHeight => StylePatch::MaxHeight(overrides.get_max_height()),
        Property::Gap => StylePatch::Gap(overrides.get_gap()),
        Property::Padding => StylePatch::Padding(overrides.get_padding()),
        Property::Margin => StylePatch::Margin(overrides.get_margin()),
        Property::Grow => StylePatch::Grow(overrides.get_grow()),
        Property::Shrink => StylePatch::Shrink(overrides.get_shrink()),
        Property::Align => StylePatch::Align(overrides.get_align()),
        Property::Justify => StylePatch::Justify(overrides.get_justify()),
        Property::OverflowX => StylePatch::OverflowX(overrides.get_overflow_x()),
        Property::OverflowY => StylePatch::OverflowY(overrides.get_overflow_y()),
        Property::ScrollAnchor => StylePatch::ScrollAnchor(overrides.get_scroll_anchor()),
        Property::Color => StylePatch::Color(overrides.get_color()),
        Property::Background => StylePatch::Background(overrides.get_background()),
        Property::BackgroundImage => {
            StylePatch::BackgroundImage(overrides.get_background_image().cloned())
        }
        Property::TextGradient => StylePatch::TextGradient(overrides.get_text_gradient().cloned()),
        Property::FontSize => StylePatch::FontSize(overrides.get_font_size()),
        Property::LineHeight => StylePatch::LineHeight(overrides.get_line_height()),
        Property::LetterSpacing => StylePatch::LetterSpacing(overrides.get_letter_spacing()),
        Property::FontFamily => {
            StylePatch::FontFamily(overrides.get_font_family().map(<[_]>::to_vec))
        }
        Property::FontWeight => StylePatch::FontWeight(overrides.get_font_weight()),
        Property::WhiteSpace => StylePatch::WhiteSpace(overrides.get_white_space()),
        Property::TextOverflow => StylePatch::TextOverflow(overrides.get_text_overflow()),
        Property::LineClamp => StylePatch::LineClamp(overrides.get_line_clamp()),
        Property::FieldSizing => StylePatch::FieldSizing(overrides.get_field_sizing()),
        Property::BorderWidth => StylePatch::BorderWidth(overrides.get_border_width()),
        Property::BorderColor => StylePatch::BorderColor(overrides.get_border_color()),
        Property::BorderStyle => StylePatch::BorderStyle(overrides.get_border_style()),
        Property::Radius => StylePatch::Radius(overrides.get_radius()),
        Property::Opacity => StylePatch::Opacity(overrides.get_opacity()),
        Property::BoxShadow => StylePatch::BoxShadow(overrides.get_box_shadow()),
        Property::CaptionSide => StylePatch::CaptionSide(overrides.get_caption_side()),
    }));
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
