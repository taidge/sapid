use glory::prelude::*;
pub fn demo(theme: sapid::Theme) -> impl Widget {
    sapid::simple_grid("minimum-columns")
        .theme(theme.clone())
        .columns(3)
        .gap(16.)
        .class("site-simple-minimum")
        .items((1..=5).map(|i| {
            sapid::grid_item(i.to_string()).fill(controls::grid_demo_cell(i.to_string(), &theme))
        }))
}

#[allow(unused_imports)]
mod controls {
    use glory::prelude::*;
    use glory::style::{Color, FlexWrap};
    use sapid::{Size, Theme};

    pub fn grid_demo_cell(label: String, theme: &Theme) -> impl Widget {
        let (background, color) = if theme.scheme == sapid::ColorScheme::Dark {
            (theme.surface, theme.muted)
        } else {
            (
                glory::style::Color(231, 245, 255, 255),
                glory::style::Color(34, 139, 230, 255),
            )
        };
        view()
            .style(
                Style::new()
                    .display(Display::Flex)
                    .padding(glory::style::Edges::all(16.))
                    .height(Length::Percent(100.))
                    .justify(Justify::Center)
                    .align(Align::Center)
                    .background(background),
            )
            .fill(
                text()
                    .style(Style::new().font_weight(700.).font_size(20.).color(color))
                    .content(label),
            )
    }
}
