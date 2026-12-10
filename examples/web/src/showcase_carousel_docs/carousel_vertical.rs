use glory::prelude::*;
pub fn demo(theme: sapid::Theme) -> impl Widget {
    let palette = theme.clone();
    sapid::carousel()
        .theme(theme)
        .name("Vertical orientation")
        .class("showcase-number-carousel showcase-carousel-vertical")
        .count(5usize)
        .viewport_height(200.)
        .control_size(26.)
        .controls_offset(12.)
        .orientation(glory::render::Orientation::Vertical)
        .with_indicators(true)
        .render_slide(move |index| {
            sapid::box_()
                .theme(palette.clone())
                .class("showcase-carousel-number")
                .style(
                    Style::new()
                        .display(Display::Flex)
                        .height(Length::Px(200.))
                        .background(palette.accent)
                        .color(palette.on_accent)
                        .font_size(50.)
                        .font_weight(700.)
                        .align(Align::Center)
                        .justify(Justify::Center),
                )
                .fill(text().content((index + 1).to_string()))
        })
}
