use glory::prelude::*;

pub fn demo(theme: sapid::Theme) -> impl Widget {
    sapid::badge()
        .theme(theme)
        .variant(sapid::BadgeVariant::Solid)
        .content("Full width badge")
        .style(
            Style::new()
                .justify(Justify::Center)
                .width(Length::Percent(100.)),
        )
}
