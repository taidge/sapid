use glory::prelude::*;
pub fn demo(theme: sapid::Theme) -> impl Widget {
    sapid::stack()
        .theme(theme.clone())
        .align(Align::Start)
        .gap(12.)
        .fill((
            sapid::mark()
                .theme(theme.clone())
                .content("Theme highlight"),
            sapid::mark()
                .theme(theme.clone())
                .style(
                    Style::new()
                        .background(Color(255, 229, 143, 255))
                        .color(Color(70, 45, 0, 255)),
                )
                .content("Amber review note"),
            sapid::mark()
                .theme(theme.clone())
                .style(
                    Style::new()
                        .background(Color(205, 238, 222, 255))
                        .color(Color(12, 65, 40, 255)),
                )
                .content("Green approval note"),
        ))
}
