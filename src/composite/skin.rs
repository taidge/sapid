//! Shared finite presentation for static and keyed composite controls.
use crate::{Size, Theme};
use glory::render::Orientation;
use glory::style::StylePatch;
use glory::style::{
    Align, BorderStyle, Color, Display, Edges, FlexDirection, FlexWrap, Justify, Length, Style,
    WhiteSpace,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccordionVariant {
    #[default]
    Default,
    Contained,
    Filled,
    Separated,
}

pub(crate) fn accordion_trigger(theme: &Theme, size: Size, leading: bool) -> Style {
    let mut style = theme.control(size);
    style.apply_patch(StylePatch::Display(Some(Display::Flex)));
    style.apply_patch(StylePatch::Align(Some(Align::Center)));
    style.apply_patch(StylePatch::Justify(Some(if leading {
        Justify::Start
    } else {
        Justify::Between
    })));
    style.apply_patch(StylePatch::Gap(Some(12.)));
    style.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
    style.apply_patch(StylePatch::BorderWidth(Some(Edges::all(0.))));
    style.apply_patch(StylePatch::Radius(Some(0.)));
    style.apply_patch(StylePatch::Width(Some(Length::Percent(100.))));
    style.apply_patch(StylePatch::WhiteSpace(Some(WhiteSpace::Normal)));
    style
}

pub(crate) fn accordion_item(
    theme: &Theme,
    variant: AccordionVariant,
    open: bool,
    radius: Option<f64>,
) -> Style {
    let mut style = Style::new()
        .border_style(BorderStyle::Solid)
        .border_color(theme.border);
    style.apply_patch(StylePatch::BorderWidth(Some(match variant {
        AccordionVariant::Default => Edges {
            top: 0.,
            right: 0.,
            bottom: 1.,
            left: 0.,
        },
        AccordionVariant::Filled => Edges::all(0.),
        _ => Edges::all(1.),
    })));
    if radius.is_some() || variant != AccordionVariant::Default {
        style.apply_patch(StylePatch::Radius(Some(radius.unwrap_or(theme.radius))));
    }
    if variant == AccordionVariant::Filled || variant == AccordionVariant::Separated && open {
        style.apply_patch(StylePatch::Background(Some(theme.surface)));
    }
    style
}

pub(crate) fn accordion_root(variant: AccordionVariant) -> Style {
    crate::composite::column(if variant == AccordionVariant::Separated {
        12.
    } else {
        0.
    })
}

pub(crate) fn chevron(
    scope: &glory::Scope,
    open: glory::Vary<bool>,
    color: Color,
    size: f64,
    rotate: bool,
) -> glory::ui::Graphic {
    use glory::render::{GraphicPoint as P, PathCommand as C};
    glory::ui::graphic()
        .class("sapid-disclosure-chevron")
        .drawing(scope.bond(move || {
            let points = if rotate && open.get() {
                [(5., 8.), (12., 15.), (19., 8.)]
            } else {
                [(8., 5.), (15., 12.), (8., 19.)]
            };
            glory::render::GraphicProps {
                commands: vec![
                    C::Move(P::new(points[0].0, points[0].1)),
                    C::Line(P::new(points[1].0, points[1].1)),
                    C::Line(P::new(points[2].0, points[2].1)),
                ],
                stroke: Some(glory::render::GraphicStroke {
                    color,
                    width: 1.7,
                    cap: glory::render::StrokeCap::Round,
                }),
                ..Default::default()
            }
        }))
        .style(
            Style::new()
                .width(Length::Px(size))
                .height(Length::Px(size))
                .shrink(0.),
        )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsVariant {
    #[default]
    Default,
    Outline,
    Pills,
}

pub(crate) fn tab(
    theme: &Theme,
    size: Size,
    variant: TabsVariant,
    axis: Orientation,
    selected: bool,
    grow: bool,
) -> Style {
    let mut style = theme.control(size);
    style.apply_patch(StylePatch::Shrink(Some(0.)));
    style.apply_patch(StylePatch::Grow(Some(if grow { 1. } else { 0. })));
    style.apply_patch(StylePatch::MinWidth(Some(Length::Px(0.))));
    style.apply_patch(StylePatch::WhiteSpace(Some(WhiteSpace::NoWrap)));
    style.apply_patch(StylePatch::Color(Some(if selected {
        theme.accent_text
    } else {
        theme.foreground
    })));
    style.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
    style.apply_patch(StylePatch::BorderColor(Some(if selected {
        theme.accent
    } else {
        Color(0, 0, 0, 0)
    })));
    style.apply_patch(StylePatch::Radius(Some(
        if variant != TabsVariant::Default {
            theme.radius
        } else {
            0.
        },
    )));
    style.apply_patch(StylePatch::BorderWidth(Some(match variant {
        TabsVariant::Pills => Edges::all(0.),
        TabsVariant::Outline => Edges::all(1.),
        TabsVariant::Default if axis == Orientation::Vertical => Edges {
            left: 2.,
            top: 0.,
            right: 0.,
            bottom: 0.,
        },
        TabsVariant::Default => Edges {
            left: 0.,
            top: 0.,
            right: 0.,
            bottom: 2.,
        },
    })));
    if selected {
        style.apply_patch(StylePatch::FontWeight(Some(600.)));
        if variant == TabsVariant::Pills {
            style.apply_patch(StylePatch::Background(Some(theme.accent)));
            style.apply_patch(StylePatch::Color(Some(theme.on_accent)));
        } else if variant == TabsVariant::Outline {
            style.apply_patch(StylePatch::Background(Some(theme.surface)));
            style.apply_patch(StylePatch::BorderColor(Some(theme.border)));
        }
    }
    style
}

pub(crate) fn tab_list(
    theme: &Theme,
    variant: TabsVariant,
    axis: Orientation,
    unstyled: bool,
) -> Style {
    let mut style = Style::new()
        .display(Display::Flex)
        .flex_direction(if axis == Orientation::Horizontal {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        })
        .gap(if variant == TabsVariant::Pills {
            6.
        } else {
            0.
        });
    style.apply_patch(StylePatch::Shrink(Some(0.)));
    if axis == Orientation::Horizontal {
        style.apply_patch(StylePatch::FlexWrap(Some(FlexWrap::Wrap)));
    }
    if !unstyled && variant != TabsVariant::Pills {
        style.apply_patch(StylePatch::BorderStyle(Some(BorderStyle::Solid)));
        style.apply_patch(StylePatch::BorderColor(Some(theme.border)));
        style.apply_patch(StylePatch::BorderWidth(Some(
            if axis == Orientation::Horizontal {
                Edges {
                    bottom: 1.,
                    top: 0.,
                    left: 0.,
                    right: 0.,
                }
            } else {
                Edges {
                    right: 1.,
                    top: 0.,
                    left: 0.,
                    bottom: 0.,
                }
            },
        )));
    }
    style
}

pub(crate) fn tabs_root(axis: Orientation) -> Style {
    let mut style = crate::composite::column(0.);
    if axis == Orientation::Vertical {
        style.apply_patch(StylePatch::FlexDirection(Some(FlexDirection::Row)));
    }
    style.apply_patch(StylePatch::MinWidth(Some(Length::Px(0.))));
    style
}
