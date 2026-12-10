use super::*;

pub(super) fn check_indicator(
    scope: &Scope,
    theme: crate::Theme,
    checked: Vary<BTreeMap<String, glory::render::TreeCheckState>>,
    key: String,
    enabled: Vary<bool>,
) -> impl Widget {
    let style_checked = checked.clone();
    let style_enabled = enabled.clone();
    let style_key = key.clone();
    let style_theme = theme.clone();
    let style = scope.bond(move || {
        let state = style_checked
            .get()
            .get(&style_key)
            .copied()
            .unwrap_or(glory::render::TreeCheckState::Unchecked);
        let active = state != glory::render::TreeCheckState::Unchecked;
        let disabled = !style_enabled.get();
        Style::new()
            .display(Display::Flex)
            .align(Align::Center)
            .justify(glory::style::Justify::Center)
            .width(Length::Px(18.))
            .height(Length::Px(18.))
            .min_width(Length::Px(18.))
            .shrink(0.)
            .padding(Edges::all(0.))
            .border_width(Edges::all(1.))
            .border_style(BorderStyle::Solid)
            .border_color(if active {
                style_theme.accent
            } else {
                style_theme.border
            })
            .background(if disabled {
                style_theme.disabled
            } else if active {
                style_theme.accent
            } else {
                style_theme.input
            })
            .radius(style_theme.radius)
            .pointer_events(glory::style::PointerEvents::None)
    });
    let drawing = scope.bond(move || {
        let values = checked.get();
        let state = values
            .get(&key)
            .copied()
            .unwrap_or(glory::render::TreeCheckState::Unchecked);
        let p = glory::render::GraphicPoint::new;
        let commands = match state {
            glory::render::TreeCheckState::Checked => vec![
                glory::render::PathCommand::Move(p(5., 12.)),
                glory::render::PathCommand::Line(p(10., 17.)),
                glory::render::PathCommand::Line(p(19., 7.)),
            ],
            glory::render::TreeCheckState::Mixed => vec![
                glory::render::PathCommand::Move(p(6., 12.)),
                glory::render::PathCommand::Line(p(18., 12.)),
            ],
            glory::render::TreeCheckState::Unchecked => Vec::new(),
        };
        glory::render::GraphicProps {
            width: 24.,
            height: 24.,
            commands,
            stroke: Some(glory::render::GraphicStroke {
                color: if enabled.get() {
                    theme.on_accent
                } else {
                    theme.disabled_text
                },
                width: 2.,
                cap: glory::render::StrokeCap::Round,
            }),
            alternative: None,
            ..Default::default()
        }
    });
    glory::ui::view()
        .class("sapid-tree-check sapid-tree-check-indicator")
        .style(style)
        .fill(
            glory::ui::graphic()
                .class("sapid-tree-check-icon")
                .drawing(drawing)
                .style(
                    Style::new()
                        .width(Length::Px(12.))
                        .height(Length::Px(12.))
                        .pointer_events(glory::style::PointerEvents::None),
                ),
        )
}
fn guide_element(
    class: &str,
    direction: Direction,
    offset: f64,
    horizontal: bool,
    last: bool,
    color: glory::style::Color,
) -> Box<dyn Widget> {
    let (left, right) = if direction == Direction::Rtl {
        (None, Some(Length::Px(offset)))
    } else {
        (Some(Length::Px(offset)), None)
    };
    Box::new(
        glory::ui::view()
            .class(format!("sapid-tree-guide {class}"))
            .style(
                Style::new()
                    .position(glory::style::Position::Absolute)
                    .top(if horizontal {
                        Length::Percent(50.)
                    } else {
                        // Absolute insets start inside the row's 1px border.
                        // Include that border so adjacent row segments meet.
                        Length::Px(-1.)
                    })
                    .with_patch(StylePatch::Left(left))
                    .with_patch(StylePatch::Right(right))
                    .with_patch(StylePatch::Bottom((!horizontal).then_some(if last {
                        Length::Percent(50.)
                    } else {
                        Length::Px(-1.)
                    })))
                    .width(if horizontal {
                        Length::Px(10.)
                    } else {
                        Length::Px(0.)
                    })
                    .with_patch(StylePatch::Height(if horizontal {
                        Some(Length::Px(0.))
                    } else {
                        None
                    }))
                    .border_width(if horizontal {
                        Edges {
                            top: 1.,
                            ..Edges::all(0.)
                        }
                    } else {
                        Edges {
                            left: 1.,
                            ..Edges::all(0.)
                        }
                    })
                    .border_style(BorderStyle::Solid)
                    .border_color(color)
                    .pointer_events(glory::style::PointerEvents::None),
            ),
    )
}
pub(super) fn guides(
    row: &TreeRow,
    direction: Direction,
    color: glory::style::Color,
) -> Vec<Box<dyn Widget>> {
    if row.level <= 1 {
        return Vec::new();
    }
    let mut result = row
        .line_guides
        .iter()
        .enumerate()
        .filter(|(_, show)| **show)
        .map(|(index, _)| {
            guide_element(
                "sapid-tree-guide-line",
                direction,
                8. + (index + 1) as f64 * 20. - 10.,
                false,
                false,
                color,
            )
        })
        .collect::<Vec<_>>();
    let offset = 8. + f64::from(row.level - 1) * 20. - 10.;
    let last = row.position + 1 == row.count;
    result.push(guide_element(
        "sapid-tree-branch-vertical",
        direction,
        offset,
        false,
        last,
        color,
    ));
    result.push(guide_element(
        "sapid-tree-branch-horizontal",
        direction,
        offset,
        true,
        false,
        color,
    ));
    result
}
