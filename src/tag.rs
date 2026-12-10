//! Shared dimensions for passive pills and accepted editable tags.
use crate::{Size, Theme};
use glory::style::StylePatch;
use glory::style::{Align, Display, Edges, FlexDirection, Length, Limit, Style};

pub(crate) fn remove_side(size: Size) -> f64 {
    match size {
        Size::ExtraSmall => 16.0,
        Size::Small => 18.0,
        Size::Medium => 20.0,
        Size::Large => 24.0,
        Size::ExtraLarge => 28.0,
    }
}

pub(crate) fn style(theme: &Theme, size: Size, rounded: bool) -> Style {
    let mut style = theme.label(size);
    style.apply_patch(StylePatch::Display(Some(Display::InlineFlex)));
    style.apply_patch(StylePatch::FlexDirection(Some(FlexDirection::Row)));
    style.apply_patch(StylePatch::Align(Some(Align::Center)));
    style.apply_patch(StylePatch::Gap(Some(4.0)));
    style.apply_patch(StylePatch::Shrink(Some(0.)));
    style.apply_patch(StylePatch::MaxWidth(Some(Limit::Percent(100.0))));
    style.apply_patch(StylePatch::Background(Some(theme.accent_soft)));
    style.apply_patch(StylePatch::Color(Some(theme.accent_text)));
    style.apply_patch(StylePatch::FontSize(Some(
        (theme
            .typography(crate::TypographyRole::Control, size)
            .font_size
            - 2.0)
            .max(0.0),
    )));
    style.apply_patch(StylePatch::LineHeight(Some(remove_side(size))));
    style.apply_patch(StylePatch::Padding(Some(Edges {
        top: 2.0,
        bottom: 2.0,
        left: 8.0,
        right: 4.0,
    })));
    style.apply_patch(StylePatch::Radius(Some(if rounded {
        999.0
    } else {
        theme.radius
    })));
    style
}

pub(crate) fn label_style() -> Style {
    Style::new()
        .min_width(Length::Px(0.))
        .overflow_x(glory::style::Overflow::Hidden)
        .white_space(glory::style::WhiteSpace::NoWrap)
        .shrink(1.)
}

pub(crate) fn remove_style(size: Size) -> Style {
    let side = Length::Px(remove_side(size));
    Style::new()
        .width(side)
        .height(side)
        .min_width(side)
        .min_height(side)
        .padding(Edges::all(0.0))
        .radius(999.0)
}

/// One wrapping surface for accepted tokens and their existing intrinsic editor.
/// Presentation sources never own editing, selection or composition state.
pub(crate) struct EditorFrame {
    classes: String,
    pub style: glory::Vary<Style>,
    pub focused: glory::Cage<bool>,
    pub input: glory::Vary<Style>,
}
#[derive(Clone, Copy)]
pub(crate) struct EditorActions {
    pub wrapped: bool,
    pub leading: bool,
    pub trailing: u8,
}
pub(crate) fn editor_frame(
    scope: &glory::Scope,
    common: &crate::appearance::Common,
    enabled: glory::Vary<bool>,
    metadata: glory::Vary<Option<Box<glory::render::Semantics>>>,
    actions: EditorActions,
) -> EditorFrame {
    use glory::style::{Color, FlexWrap, Position};
    let focused = scope.cage(false);
    let own = common.style.clone();
    let theme = common.theme.clone();
    let size = common.size;
    let plain = common.unstyled;
    let frame_enabled = enabled.clone();
    let style = scope.bond(move || {
        let mut style = if plain {
            Style::new()
        } else {
            theme.control(size)
        };
        style.apply_patch(StylePatch::Display(Some(Display::Flex)));
        style.apply_patch(StylePatch::FlexDirection(Some(FlexDirection::Row)));
        style.apply_patch(StylePatch::FlexWrap(Some(FlexWrap::Wrap)));
        style.apply_patch(StylePatch::Align(Some(Align::Center)));
        style.apply_patch(StylePatch::Gap(Some(4.)));
        style.apply_patch(StylePatch::Position(Some(Position::Relative)));
        style.apply_patch(StylePatch::Width(Some(Length::Percent(100.))));
        style.apply_patch(StylePatch::MinWidth(Some(Length::Px(0.))));
        style.apply_patch(StylePatch::MaxWidth(Some(Limit::Percent(100.))));
        style.apply_patch(StylePatch::Padding(Some(Edges::all(if plain {
            0.
        } else {
            4.
        }))));
        if !plain {
            if !frame_enabled.get() {
                style.apply_patch(StylePatch::Background(Some(theme.disabled)));
                style.apply_patch(StylePatch::Color(Some(theme.disabled_text)));
            }
            if metadata.with(|v| v.as_ref().is_some_and(|s| s.invalid)) {
                style.apply_patch(StylePatch::BorderColor(Some(theme.danger)));
            } else if focused.get() {
                style.apply_patch(StylePatch::BorderColor(Some(theme.focus_ring)));
            }
        }
        crate::appearance::merge(style, own.get())
    });
    let own = common.style.clone();
    let theme = common.theme.clone();
    let input = scope.bond(move || {
        let source = own.get();
        let mut style = if plain {
            Style::new()
        } else {
            theme.control(size)
        };
        style.apply_patch(StylePatch::Width(Some(if actions.wrapped {
            Length::Percent(100.)
        } else {
            Length::Px(72.)
        })));
        style.apply_patch(StylePatch::MinWidth(Some(Length::Px(0.))));
        let input_height = Length::Px(
            1.6 * source
                .get_font_size()
                .or(style.get_font_size())
                .unwrap_or(14.),
        );
        style.apply_patch(StylePatch::Height(Some(input_height)));
        style.apply_patch(StylePatch::MinHeight(Some(input_height)));
        style.apply_patch(StylePatch::Grow((!actions.wrapped).then_some(1.)));
        style.apply_patch(StylePatch::Shrink(Some(1.)));
        style.apply_patch(StylePatch::Padding(Some(Edges {
            left: if actions.leading { 38. } else { 0. },
            right: match actions.trailing {
                0 => 0.,
                1 => 38.,
                _ => 64.,
            },
            top: 0.,
            bottom: 0.,
        })));
        style.apply_patch(StylePatch::BorderWidth(Some(Edges::all(0.))));
        style.apply_patch(StylePatch::Background(Some(Color(0, 0, 0, 0))));
        style.apply_patch(StylePatch::Radius(Some(0.)));
        if !plain && !enabled.get() {
            style.apply_patch(StylePatch::Color(Some(theme.disabled_text)));
        }
        style.apply_patch(StylePatch::Color(source.get_color().or(style.get_color())));
        style.apply_patch(StylePatch::FontFamily(
            source
                .get_font_family()
                .or(style.get_font_family())
                .map(<[_]>::to_vec),
        ));
        style.apply_patch(StylePatch::FontSize(
            source.get_font_size().or(style.get_font_size()),
        ));
        style.apply_patch(StylePatch::FontWeight(
            source.get_font_weight().or(style.get_font_weight()),
        ));
        style.apply_patch(StylePatch::LineHeight(
            source.get_line_height().or(style.get_line_height()),
        ));
        style.apply_patch(StylePatch::LetterSpacing(
            source.get_letter_spacing().or(style.get_letter_spacing()),
        ));
        style
    });
    EditorFrame {
        classes: format!(
            "{} {}{}",
            common.theme.class(),
            common.size.class(),
            if common.unstyled {
                " sapid-unstyled"
            } else {
                ""
            }
        ),
        style: style.into(),
        focused,
        input: input.into(),
    }
}
impl EditorFrame {
    pub fn mount(
        &self,
        scope: &glory::Scope,
        id: glory::render::SemanticId,
        class: &str,
    ) -> glory::ui::Result<glory::Scope> {
        use glory::ui::Widget;
        let reference = scope.cage(None);
        glory::ui::view()
            .class(format!("{class} {}", self.classes))
            .style(self.style.clone())
            .semantics(Some(Box::new(glory::render::Semantics {
                id: Some(id),
                ..Default::default()
            })))
            .node_ref(reference)
            .show_in(scope)?;
        scope.child_in(reference.get().ok_or(glory::ui::Error::Gone)?)
    }
}
