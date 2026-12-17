//! Compact single-value selection over the same genuine RadioGroup protocol.
use crate::floating_indicator::Geometry;
use crate::radio::{Radio, RadioGroup, radio, radio_group};
use glory::render::{Event, EventKind, FocusMode, NodeId, Orientation};
use glory::style::StylePatch;
use glory::style::{Length, PointerEvents, Position, Style};
use glory::ui::{Result, Widget};
use glory::{Cage, Scope, Vary};

pub(crate) fn selection_marker(scope: &Scope, bounds: Cage<Option<Geometry>>) -> glory::ui::View {
    glory::ui::view()
        .class(scope.bond(move || {
            if bounds.get().is_some() {
                "sapid-segment-indicator is-positioned"
            } else {
                "sapid-segment-indicator"
            }
            .to_owned()
        }))
        .style(scope.bond(move || {
            let mut style = Style::new().pointer_events(PointerEvents::None);
            style.apply_patch(StylePatch::Position(Some(Position::Absolute)));
            if let Some(geometry) = bounds.get() {
                let rect = geometry.target;
                // Express indicator bounds as percentages of the measured track
                // so any ancestor CSS scale transform cancels out between the
                // viewport bounds query and local track coordinates.
                let (left, top, width, height) = (
                    rect.x / geometry.width * 100.,
                    rect.y / geometry.height * 100.,
                    rect.width / geometry.width * 100.,
                    rect.height / geometry.height * 100.,
                );
                if [left, top, width, height].into_iter().all(f64::is_finite) {
                    style.apply_patch(StylePatch::Left(Some(Length::Percent(left))));
                    style.apply_patch(StylePatch::Top(Some(Length::Percent(top))));
                    style.apply_patch(StylePatch::Width(Some(Length::Percent(width))));
                    style.apply_patch(StylePatch::Height(Some(Length::Percent(height))));
                }
            }
            style
        }))
}

pub struct Segment {
    inner: Radio,
    class: Vary<String>,
}
pub fn segment(value: impl Into<String>) -> Segment {
    Segment {
        inner: radio(value),
        class: "".into(),
    }
}
impl Segment {
    pub fn label(mut self, value: impl Into<Vary<String>>) -> Self {
        self.inner = self.inner.label(value);
        self
    }
    pub fn enabled(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.inner = self.inner.enabled(value);
        self
    }
    pub fn name(mut self, value: impl Into<Vary<String>>) -> Self {
        self.inner = self.inner.name(value);
        self
    }
    pub fn class(mut self, value: impl Into<Vary<String>>) -> Self {
        self.class = value.into();
        self
    }
    pub fn style(mut self, value: impl Into<Vary<glory::style::Style>>) -> Self {
        self.inner = self.inner.style(value);
        self
    }
    pub fn node_ref(mut self, value: Cage<Option<NodeId>>) -> Self {
        self.inner = self.inner.node_ref(value);
        self
    }
    pub fn on(mut self, kind: EventKind, handler: impl FnMut(Event) + 'static) -> Self {
        self.inner = self.inner.on(kind, handler);
        self
    }
}

pub struct SegmentedControl {
    inner: Option<RadioGroup>,
    class: Vary<String>,
    segments: Vec<Segment>,
    full_width: Vary<bool>,
    radius: Option<Vary<f64>>,
    item_borders: Vary<bool>,
}
pub fn segmented_control(key: impl Into<String>) -> SegmentedControl {
    SegmentedControl {
        inner: Some(radio_group(key).orientation(Orientation::Horizontal)),
        class: "".into(),
        segments: Vec::new(),
        full_width: false.into(),
        radius: None,
        item_borders: true.into(),
    }
}
impl SegmentedControl {
    /// Fill the available row with equal-width segments, retaining the same controls.
    pub fn full_width(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.full_width = value.into();
        self
    }
    /// Corner radius in logical pixels for the track and selection indicator.
    pub fn radius(mut self, value: impl Into<Vary<f64>>) -> Self {
        self.radius = Some(value.into());
        self
    }
    /// Show dividers between adjacent unselected segments.
    pub fn with_item_borders(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.item_borders = value.into();
        self
    }
    fn map(mut self, update: impl FnOnce(RadioGroup) -> RadioGroup) -> Self {
        self.inner = self.inner.take().map(update);
        self
    }
    pub fn theme(self, value: crate::Theme) -> Self {
        self.map(|group| group.theme(value))
    }
    pub fn size(self, value: crate::Size) -> Self {
        self.map(|group| group.size(value))
    }
    pub fn unstyled(self) -> Self {
        self.map(RadioGroup::unstyled)
    }
    pub fn class(mut self, value: impl Into<Vary<String>>) -> Self {
        self.class = value.into();
        self
    }
    pub fn style(self, value: impl Into<Vary<glory::style::Style>>) -> Self {
        self.map(|group| group.style(value))
    }
    pub fn name(self, value: impl Into<Vary<String>>) -> Self {
        self.map(|group| group.name(value))
    }
    pub fn label(self, value: impl Into<Vary<String>>) -> Self {
        self.map(|group| group.label(value))
    }
    pub fn enabled(self, value: impl Into<Vary<bool>>) -> Self {
        self.map(|group| group.enabled(value))
    }
    /// The group itself owns the member tab stops; Auto is the valid root mode.
    pub fn focus(self, value: FocusMode) -> Self {
        self.map(|group| group.focus(value))
    }
    pub fn node_ref(self, value: Cage<Option<NodeId>>) -> Self {
        self.map(|group| group.node_ref(value))
    }
    pub fn on(self, kind: EventKind, handler: impl FnMut(Event) + 'static) -> Self {
        self.map(|group| group.on(kind, handler))
    }
    pub fn field(self, value: crate::FieldControl) -> Self {
        self.map(|group| group.field(value))
    }
    pub fn form_name(self, value: impl Into<String>) -> Self {
        self.map(|group| group.form_name(value))
    }
    pub fn value(self, value: impl Into<Vary<String>>) -> Self {
        self.map(|group| group.value(value))
    }
    pub fn default_value(self, value: impl Into<String>) -> Self {
        self.map(|group| group.default_value(value))
    }
    pub fn required(self, value: impl Into<Vary<bool>>) -> Self {
        self.map(|group| group.required(value))
    }
    pub fn readonly(self, value: impl Into<Vary<bool>>) -> Self {
        self.map(|group| group.readonly(value))
    }
    pub fn invalid(self, value: impl Into<Vary<bool>>) -> Self {
        self.map(|group| group.invalid(value))
    }
    pub fn on_value_change(self, handler: impl FnMut(String) + 'static) -> Self {
        self.map(|group| group.on_value_change(handler))
    }
    pub fn orientation(self, value: Orientation) -> Self {
        self.map(|group| group.orientation(value))
    }
    pub fn loop_focus(self, value: bool) -> Self {
        self.map(|group| group.loop_focus(value))
    }
    pub fn direction(self, value: glory::render::Direction) -> Self {
        self.map(|group| group.direction(value))
    }
    pub fn typeahead(self, value: crate::TypeaheadConfig) -> Self {
        self.map(|group| group.typeahead(value))
    }
    pub fn segment(mut self, value: Segment) -> Self {
        if self.segments.len() <= crate::radio::MAX_RADIO_GROUP_ITEMS {
            self.segments.push(value);
        }
        self
    }
    pub fn segments(mut self, values: impl IntoIterator<Item = Segment>) -> Self {
        let remaining =
            (crate::radio::MAX_RADIO_GROUP_ITEMS + 1).saturating_sub(self.segments.len());
        self.segments.extend(values.into_iter().take(remaining));
        self
    }
}
impl Widget for SegmentedControl {
    fn build(&mut self, scope: &Scope) -> Result {
        let class = self.class.clone();
        let borders = self.item_borders.clone();
        let mut group = self
            .inner
            .take()
            .ok_or(glory::ui::Error::Gone)?
            .stretch_segments(self.full_width.clone(), self.radius.take())
            .class(scope.bond(move || {
                let dividers = if borders.get() {
                    "sapid-segment-dividers"
                } else {
                    ""
                };
                format!("sapid-segmented-control {dividers} {}", class.get())
            }));
        for segment in self.segments.drain(..) {
            let class = segment.class;
            group = group.radio(
                segment
                    .inner
                    .class(scope.bond(move || format!("sapid-segment {}", class.get()))),
            );
        }
        group.show_in(scope)
    }
}
