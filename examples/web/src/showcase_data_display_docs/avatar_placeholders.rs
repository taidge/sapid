use glory::prelude::*;

pub fn demo(theme: sapid::Theme) -> impl Widget {
    sapid::group()
        .theme(theme.clone())
        .justify(Justify::Center)
        .gap(16.)
        .fill((
            sapid::avatar("User")
                .theme(theme.clone())
                .fallback_icon(sapid::Icon::User),
            sapid::avatar("Blue user")
                .theme(theme.clone())
                .fallback_icon(sapid::Icon::User)
                .style(
                    Style::new()
                        .background(theme.accent)
                        .color(Color(255, 255, 255, 255)),
                ),
            sapid::avatar("Vernon Ross")
                .theme(theme.clone())
                .fallback("VR")
                .style(
                    Style::new()
                        .background(Color(255, 227, 227, 255))
                        .color(Color(224, 49, 49, 255)),
                ),
            sapid::avatar("Favorite")
                .theme(theme)
                .fallback_icon(sapid::Icon::Star),
        ))
}
