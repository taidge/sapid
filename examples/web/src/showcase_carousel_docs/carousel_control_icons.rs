use glory::prelude::*;
pub fn demo(theme: sapid::Theme) -> impl Widget {
    let palette = theme.clone();
    sapid::carousel()
        .theme(theme)
        .class("showcase-number-carousel")
        .name("Custom arrow controls")
        .viewport_height(180.)
        .count(5usize)
        .control_size(26.)
        .controls_offset(12.)
        .control_icons(sapid::Icon::ArrowLeft, sapid::Icon::ArrowRight)
        .render_slide(move |index| {
            sapid::box_()
                .theme(palette.clone())
                .style(
                    Style::new()
                        .display(Display::Flex)
                        .height(Length::Px(180.))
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
