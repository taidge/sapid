//! Intrinsic document text and structure; no HTML/backend escape hatches.
use glory::render::{Descriptor, DocumentPart, NodeId, Props, TextKind};
use glory::style::StylePatch;
use glory::style::{BorderStyle, Display, Edges, Family, FlexDirection, Style};
use glory::ui::{Children, IntoChildren, Result, Widget};
use glory::{Cage, Scope, Vary};

use crate::appearance::{Common, configure};

pub const MAX_DOCUMENT_ITEMS: usize = 256;
pub(crate) fn extend_bounded<T>(
    values: &mut Vec<T>,
    incoming: impl IntoIterator<Item = T>,
    limit: usize,
) {
    let remaining = (limit + 1).saturating_sub(values.len());
    values.extend(incoming.into_iter().take(remaining));
}

macro_rules! document_methods {
    ($($theme_override:ident, $size_override:ident)?) => {
        pub fn theme(mut self, theme: crate::Theme) -> Self {
            self.common.theme = theme;
            $(self.$theme_override=Some(self.common.theme.clone());)?
            self
        }
        pub fn size(mut self, size: crate::Size) -> Self {
            self.common.size = size;
            $(self.$size_override=Some(size);)?
            self
        }
        pub fn unstyled(mut self) -> Self {
            self.common.unstyled = true;
            self
        }
        pub fn class(mut self, class: impl Into<Vary<String>>) -> Self {
            self.common.class = class.into();
            self
        }
        pub fn style(mut self, style: impl Into<Vary<Style>>) -> Self {
            self.common.style = style.into();
            self
        }
        pub fn node_ref(mut self, reference: Cage<Option<NodeId>>) -> Self {
            self.common.node_ref = Some(reference);
            self
        }
    };
}
fn take(children: &mut Children) -> Children {
    std::mem::replace(children, ().into_children())
}
fn column(gap: f64) -> Style {
    Style::new()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}
fn inline_style(common: &Common, kind: TextKind) -> Style {
    let mut style = common.theme.label(common.size);
    style.apply_patch(StylePatch::FontWeight(Some(400.0)));
    match kind {
        TextKind::Code => {
            style.apply_patch(StylePatch::FontFamily(Some(vec![Family::Mono])));
            style.apply_patch(StylePatch::Background(Some(common.theme.accent_soft)));
            style.apply_patch(StylePatch::Color(Some(common.theme.accent_text)));
            style.apply_patch(StylePatch::Padding(Some(Edges {
                top: 1.0,
                bottom: 1.0,
                left: 4.0,
                right: 4.0,
            })));
            style.apply_patch(StylePatch::Radius(Some(common.theme.radius)));
        }
        TextKind::Kbd => {
            style.apply_patch(StylePatch::FontFamily(Some(vec![Family::Mono])));
            style.apply_patch(StylePatch::Background(Some(common.theme.surface)));
            style.apply_patch(StylePatch::Padding(Some(Edges {
                top: 1.0,
                bottom: 1.0,
                left: 5.0,
                right: 5.0,
            })));
            style.apply_patch(StylePatch::BorderWidth(Some(Edges {
                top: 1.0,
                bottom: 2.0,
                left: 1.0,
                right: 1.0,
            })));
            style.apply_patch(StylePatch::BorderStyle(Some(BorderStyle::Solid)));
            style.apply_patch(StylePatch::BorderColor(Some(common.theme.border)));
            style.apply_patch(StylePatch::Radius(Some(common.theme.radius)));
        }
        TextKind::Mark => {
            style.apply_patch(StylePatch::Background(Some(common.theme.accent_soft)));
            style.apply_patch(StylePatch::Color(Some(common.theme.accent_text)));
        }
        _ => {}
    }
    style
}
macro_rules! inline_text {
    ($name:ident,$factory:ident,$kind:expr,$class:literal) => {
        pub struct $name {
            common: Common,
            content: Vary<String>,
        }
        impl Default for $name {
            fn default() -> Self {
                $factory()
            }
        }
        pub fn $factory() -> $name {
            $name {
                common: Common::default(),
                content: "".into(),
            }
        }
        impl $name {
            document_methods!();
            pub fn content(mut self, content: impl Into<Vary<String>>) -> Self {
                self.content = content.into();
                self
            }
        }
        impl Widget for $name {
            fn build(&mut self, scope: &Scope) -> Result {
                let base = inline_style(&self.common, $kind);
                configure!(self.common, glory::ui::text(), scope, $class, base)
                    .kind($kind)
                    .content(self.content.clone())
                    .show_in(scope)
            }
        }
    };
}
inline_text!(Code, code, TextKind::Code, "sapid-code");
inline_text!(Mark, mark, TextKind::Mark, "sapid-mark");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KbdPlatform {
    #[default]
    Windows,
    Mac,
    Linux,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KbdKey {
    Control,
    Alt,
    Shift,
    Meta,
    Enter,
    Escape,
    Backspace,
    Tab,
    Space,
}
impl KbdKey {
    fn label(self, platform: KbdPlatform) -> &'static str {
        match (self, platform) {
            (Self::Control, KbdPlatform::Mac) => "Control",
            (Self::Control, _) => "Ctrl",
            (Self::Alt, KbdPlatform::Mac) => "Option",
            (Self::Alt, _) => "Alt",
            (Self::Meta, KbdPlatform::Mac) => "Command",
            (Self::Meta, KbdPlatform::Windows) => "Windows",
            (Self::Meta, KbdPlatform::Linux) => "Super",
            (Self::Enter, KbdPlatform::Mac) => "Return",
            (Self::Enter, _) => "Enter",
            (Self::Shift, _) => "Shift",
            (Self::Escape, _) => "Escape",
            (Self::Backspace, _) => "Backspace",
            (Self::Tab, _) => "Tab",
            (Self::Space, _) => "Space",
        }
    }
}
/// A keyboard hint. Platform selection is explicit; no shortcut is registered.
pub struct Kbd {
    common: Common,
    content: Vary<String>,
    key: Option<KbdKey>,
    platform: KbdPlatform,
}
pub fn kbd() -> Kbd {
    Kbd {
        common: Common::default(),
        content: "".into(),
        key: None,
        platform: KbdPlatform::Windows,
    }
}
impl Kbd {
    document_methods!();
    pub fn content(mut self, content: impl Into<Vary<String>>) -> Self {
        self.content = content.into();
        self.key = None;
        self
    }
    pub fn key(mut self, key: KbdKey) -> Self {
        self.key = Some(key);
        self
    }
    pub fn platform(mut self, platform: KbdPlatform) -> Self {
        self.platform = platform;
        self
    }
}
impl Widget for Kbd {
    fn build(&mut self, scope: &Scope) -> Result {
        let content = self.key.map_or_else(
            || self.content.clone(),
            |key| key.label(self.platform).into(),
        );
        let base = inline_style(&self.common, TextKind::Kbd);
        configure!(self.common, glory::ui::text(), scope, "sapid-kbd", base)
            .kind(TextKind::Kbd)
            .content(content)
            .show_in(scope)
    }
}

/// A finite textual list, separate from Glory's virtual/windowed `List`.
pub struct TextList {
    common: Common,
    ordered: bool,
    start: Option<i32>,
    reversed: bool,
    items: Vec<TextListItem>,
}
pub fn text_list() -> TextList {
    TextList {
        common: Common::default(),
        ordered: false,
        start: None,
        reversed: false,
        items: Vec::new(),
    }
}
impl TextList {
    document_methods!();
    pub fn ordered(mut self, ordered: bool) -> Self {
        self.ordered = ordered;
        self
    }
    pub fn start(mut self, value: i32) -> Self {
        self.start = Some(value);
        self
    }
    pub fn reversed(mut self, value: bool) -> Self {
        self.reversed = value;
        self
    }
    pub fn name(mut self, name: impl Into<Vary<String>>) -> Self {
        self.common.name = Some(name.into());
        self
    }
    pub fn item(mut self, item: TextListItem) -> Self {
        extend_bounded(&mut self.items, std::iter::once(item), MAX_DOCUMENT_ITEMS);
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = TextListItem>) -> Self {
        extend_bounded(&mut self.items, items, MAX_DOCUMENT_ITEMS);
        self
    }
}
impl Widget for TextList {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.items.len() > MAX_DOCUMENT_ITEMS {
            return Err(
                glory::render::Error::InvalidProps("text list accepts at most 256 items").into(),
            );
        }
        let mut style = self.common.theme.label(self.common.size);
        style.apply_patch(StylePatch::FontWeight(Some(400.0)));
        style.apply_patch(StylePatch::Padding(Some(Edges {
            top: 0.0,
            bottom: 0.0,
            left: 24.0,
            right: 0.0,
        })));
        style.apply_patch(StylePatch::Margin(Some(Edges::all(0.0))));
        let part = if self.ordered {
            DocumentPart::OrderedList
        } else {
            DocumentPart::UnorderedList
        };
        let explicit_ordinals = self.start.is_some()
            || self.reversed
            || self.items.iter().any(|item| item.value.is_some());
        if explicit_ordinals && !self.ordered {
            return Err(glory::render::Error::InvalidProps(
                "list numbering requires an ordered list",
            )
            .into());
        }
        let mut ordinal = self.start.map(i64::from).unwrap_or(if self.reversed {
            self.items.len() as i64
        } else {
            1
        });
        for item in &mut self.items {
            if explicit_ordinals {
                if let Some(reset) = item.value {
                    ordinal = i64::from(reset);
                }
                item.ordinal = Some(ordinal);
                ordinal += if self.reversed { -1 } else { 1 };
            }
            item.common.theme = item
                .theme_override
                .as_ref()
                .cloned()
                .unwrap_or_else(|| self.common.theme.clone());
            item.common.size = item.size_override.unwrap_or(self.common.size);
            item.common.unstyled |= self.common.unstyled;
        }
        configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-text-list",
            style
        )
        .document_part(part)
        .fill(std::mem::take(&mut self.items))
        .show_in(scope)
    }
}
pub struct TextListItem {
    common: Common,
    value: Option<i32>,
    ordinal: Option<i64>,
    theme_override: Option<crate::Theme>,
    size_override: Option<crate::Size>,
    children: Children,
}
pub fn text_list_item() -> TextListItem {
    TextListItem {
        common: Common::default(),
        value: None,
        ordinal: None,
        theme_override: None,
        size_override: None,
        children: ().into_children(),
    }
}
impl TextListItem {
    document_methods!(theme_override, size_override);
    pub fn value(mut self, value: i32) -> Self {
        self.value = Some(value);
        self
    }
    pub fn fill(mut self, children: impl IntoChildren) -> Self {
        self.children = children.into_children();
        self
    }
}
impl Widget for TextListItem {
    fn build(&mut self, scope: &Scope) -> Result {
        let base = if self.theme_override.is_some() || self.size_override.is_some() {
            let mut style = self.common.theme.label(self.common.size);
            style.apply_patch(StylePatch::FontWeight(Some(400.0)));
            style
        } else {
            Style::new()
        };
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-text-list-item",
            base
        )
        .document_part(DocumentPart::ListItem);
        if let Some(ordinal) = self.ordinal {
            root = root.fill(
                glory::ui::text()
                    .class("sapid-list-ordinal")
                    .content(format!("{ordinal}. ")),
            );
        }
        root.fill(take(&mut self.children)).show_in(scope)
    }
}

/// A real quotation with independent source content and optional attribution.
pub struct Blockquote {
    common: Common,
    children: Children,
    citation: Children,
    icon: Option<crate::Icon>,
    icon_size: Vary<f64>,
    balance: Vary<bool>,
}
pub fn blockquote() -> Blockquote {
    Blockquote {
        common: Common::default(),
        children: ().into_children(),
        citation: ().into_children(),
        icon: None,
        icon_size: 36.0.into(),
        balance: false.into(),
    }
}
impl Blockquote {
    document_methods!();
    pub fn icon(mut self, icon: crate::Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Diameter of the decorative icon badge in pixels.
    pub fn icon_size(mut self, size: impl Into<Vary<f64>>) -> Self {
        self.icon_size = size.into();
        self
    }
    /// Use balanced line wrapping on web hosts with the Sapid stylesheet.
    pub fn balanced(mut self, balanced: impl Into<Vary<bool>>) -> Self {
        self.balance = balanced.into();
        self
    }
    pub fn fill(mut self, children: impl IntoChildren) -> Self {
        self.children = children.into_children();
        self
    }
    pub fn citation(mut self, children: impl IntoChildren) -> Self {
        self.citation = children.into_children();
        self
    }
}
impl Widget for Blockquote {
    fn build(&mut self, scope: &Scope) -> Result {
        let mut base = column(8.0)
            .padding(Edges {
                top: 12.0,
                bottom: 12.0,
                left: 16.0,
                right: 12.0,
            })
            .border_width(Edges {
                top: 0.0,
                bottom: 0.0,
                left: 3.0,
                right: 0.0,
            })
            .border_style(BorderStyle::Solid)
            .border_color(self.common.theme.accent);
        base.apply_patch(StylePatch::Position(Some(glory::style::Position::Relative)));
        base.apply_patch(StylePatch::Color(Some(self.common.theme.foreground)));
        base.apply_patch(StylePatch::Background(Some(self.common.theme.accent_soft)));
        base.apply_patch(StylePatch::Margin(Some(Edges::all(0.0))));
        let mut citation = glory::ui::view()
            .class("sapid-blockquote-citation")
            .fill(take(&mut self.citation));
        if !self.common.unstyled {
            citation = citation.style(self.common.theme.description(self.common.size));
        }
        let balance = self.balance.clone();
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-blockquote",
            base
        )
        .document_part(DocumentPart::Blockquote);
        if let Some(icon) = self.icon {
            let size = crate::composite::validated(scope, &self.icon_size, |v| {
                if v.is_finite() && (8.0..=128.0).contains(v) {
                    Ok(())
                } else {
                    Err(glory::render::Error::InvalidProps(
                        "blockquote icon size requires 8..=128 pixels",
                    )
                    .into())
                }
            })?;
            let theme = self.common.theme.clone();
            let surface = theme.surface;
            let color = theme.accent;
            root = root.fill(
                crate::theme_icon(icon)
                    .theme(theme)
                    .unstyled()
                    .color(color)
                    .class("sapid-blockquote-icon")
                    .icon_size(size.map(|v| v * 0.5))
                    .style(size.map(move |v| {
                        Style::new()
                            .background(surface)
                            .align(glory::style::Align::Center)
                            .justify(glory::style::Justify::Center)
                            .display(Display::InlineFlex)
                            .position(glory::style::Position::Absolute)
                            .left(glory::style::Length::Px(-v / 2.))
                            .top(glory::style::Length::Px(-v / 2.))
                            .width(glory::style::Length::Px(*v))
                            .height(glory::style::Length::Px(*v))
                            .radius(v / 2.)
                    })),
            );
        }
        root.fill(
            glory::ui::view()
                .class(scope.bond(move || {
                    if balance.get() {
                        "sapid-blockquote-body is-balanced"
                    } else {
                        "sapid-blockquote-body"
                    }
                    .to_owned()
                }))
                .fill(take(&mut self.children)),
        )
        .fill(citation)
        .show_in(scope)
    }
}

/// Presentation only; the semantic structure remains a description list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DataListOrientation {
    #[default]
    Horizontal,
    Vertical,
}
/// Description data as term/definition pairs. No selection model is implied.
pub struct DataList {
    common: Common,
    items: Vec<DataListItem>,
    orientation: DataListOrientation,
    label_width: f64,
    gap: f64,
    divider: Option<Vary<bool>>,
}
pub fn data_list() -> DataList {
    DataList {
        common: Common::default(),
        items: Vec::new(),
        orientation: DataListOrientation::Horizontal,
        label_width: 120.,
        gap: 12.,
        divider: None,
    }
}
impl DataList {
    document_methods!();
    pub fn with_divider(mut self, divider: impl Into<Vary<bool>>) -> Self {
        self.divider = Some(divider.into());
        self
    }
    pub fn orientation(mut self, orientation: DataListOrientation) -> Self {
        self.orientation = orientation;
        self
    }
    /// Fixed horizontal term column, 1..=512 CSS pixels.
    pub fn label_width(mut self, width: f64) -> Self {
        self.label_width = width;
        self
    }
    /// Gap between cells/rows, finite 0..=128 CSS pixels.
    pub fn gap(mut self, gap: f64) -> Self {
        self.gap = gap;
        self
    }
    pub fn name(mut self, name: impl Into<Vary<String>>) -> Self {
        self.common.name = Some(name.into());
        self
    }
    pub fn item(mut self, item: DataListItem) -> Self {
        extend_bounded(&mut self.items, std::iter::once(item), MAX_DOCUMENT_ITEMS);
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = DataListItem>) -> Self {
        extend_bounded(&mut self.items, items, MAX_DOCUMENT_ITEMS);
        self
    }
}
impl Widget for DataList {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.items.len() > MAX_DOCUMENT_ITEMS {
            return Err(
                glory::render::Error::InvalidProps("data list accepts at most 256 items").into(),
            );
        }
        if !self.label_width.is_finite()
            || !(1. ..=512.).contains(&self.label_width)
            || !self.gap.is_finite()
            || !(0. ..=128.).contains(&self.gap)
        {
            return Err(glory::render::Error::InvalidProps(
                "data list label width requires 1..=512 and gap requires 0..=128 finite pixels",
            )
            .into());
        }
        let structural = if self.orientation == DataListOrientation::Horizontal {
            Style::new()
                .display(Display::Grid)
                .grid_columns(glory::style::GridTracks::Tracks(vec![
                    glory::style::GridTrack::Px(self.label_width),
                    glory::style::GridTrack::Fr(1.),
                ]))
        } else {
            Style::new()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
        };
        let structural = structural
            .gap(self.gap)
            .margin(Edges::all(0.))
            .min_width(glory::style::Length::Px(0.));
        let custom = self.common.style.clone();
        self.common.style = if custom.is_reactive() {
            scope
                .bond(move || crate::appearance::merge(structural.clone(), custom.get()))
                .into()
        } else {
            crate::appearance::merge(structural, custom.get()).into()
        };
        let base = Style::new();
        let row_count = self.items.len();
        for (index, item) in self.items.iter_mut().enumerate() {
            item.common.theme = item
                .theme_override
                .take()
                .unwrap_or_else(|| self.common.theme.clone());
            item.common.size = item.size_override.unwrap_or(self.common.size);
            item.common.unstyled |= self.common.unstyled;
            if index + 1 < row_count && !item.common.unstyled {
                item.divider = self
                    .divider
                    .clone()
                    .map(|enabled| (enabled, self.orientation));
            }
        }
        configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-data-list",
            base
        )
        .document_part(DocumentPart::DescriptionList)
        .fill(std::mem::take(&mut self.items))
        .show_in(scope)
    }
}
pub struct DataListItem {
    common: Common,
    theme_override: Option<crate::Theme>,
    size_override: Option<crate::Size>,
    term: Vary<String>,
    divider: Option<(Vary<bool>, DataListOrientation)>,
    children: Children,
}
pub fn data_list_item() -> DataListItem {
    DataListItem {
        common: Common::default(),
        theme_override: None,
        size_override: None,
        term: "".into(),
        divider: None,
        children: ().into_children(),
    }
}
impl DataListItem {
    document_methods!(theme_override, size_override);
    pub fn term(mut self, term: impl Into<Vary<String>>) -> Self {
        self.term = term.into();
        self
    }
    pub fn fill(mut self, children: impl IntoChildren) -> Self {
        self.children = children.into_children();
        self
    }
}
fn description_cell_style(scope: &Scope, style: Vary<Style>, definition: bool) -> Vary<Style> {
    let mut structural = Style::new().min_width(glory::style::Length::Px(0.));
    if definition {
        structural.apply_patch(StylePatch::Margin(Some(Edges::all(0.))));
    }
    if style.is_reactive() {
        scope
            .bond(move || crate::appearance::merge(structural.clone(), style.get()))
            .into()
    } else {
        crate::appearance::merge(structural, style.get()).into()
    }
}
impl Widget for DataListItem {
    fn build(&mut self, scope: &Scope) -> Result {
        // The pair is boxless so the nearest boxed parent remains DescriptionList.
        let group = scope.create(Descriptor::new(Props::Group))?;
        let content = scope.child_in(group)?;
        let (classes, style) = self.common.appearance(
            scope,
            "sapid-data-list-term",
            self.common
                .theme
                .label(self.common.size)
                .min_width(glory::style::Length::Px(0.)),
        );
        let divider_style = |style: Vary<Style>, is_term: bool| -> Vary<Style> {
            let Some((enabled, orientation)) = self.divider.clone() else {
                return style;
            };
            if is_term && orientation == DataListOrientation::Vertical {
                return style;
            }
            let border = self.common.theme.border;
            scope
                .bond(move || {
                    let base = if enabled.get() {
                        Style::new()
                            .border_color(border)
                            .border_style(BorderStyle::Solid)
                            .border_width(Edges {
                                bottom: 1.,
                                ..Edges::all(0.)
                            })
                            .padding(Edges {
                                bottom: 6.,
                                ..Edges::all(0.)
                            })
                    } else {
                        Style::new()
                    };
                    crate::appearance::merge(base, style.get())
                })
                .into()
        };
        glory::ui::view()
            .class(classes)
            .style(description_cell_style(
                scope,
                divider_style(style, true),
                false,
            ))
            .document_part(DocumentPart::Term)
            .fill(glory::ui::text().content(self.term.clone()))
            .show_in(&content)?;
        let mut base = self.common.theme.label(self.common.size);
        base.apply_patch(StylePatch::FontWeight(Some(400.0)));
        base.apply_patch(StylePatch::Margin(Some(Edges::all(0.))));
        base.apply_patch(StylePatch::MinWidth(Some(glory::style::Length::Px(0.))));
        let (classes, style) = self
            .common
            .appearance(scope, "sapid-data-list-definition", base);
        glory::ui::view()
            .class(classes)
            .style(description_cell_style(
                scope,
                divider_style(style, false),
                true,
            ))
            .document_part(DocumentPart::Definition)
            .fill(take(&mut self.children))
            .show_in(&content)?;
        scope.retain(content)?;
        publish_reference(scope, self.common.node_ref, group)
    }
}
fn publish_reference(
    scope: &Scope,
    reference: Option<Cage<Option<NodeId>>>,
    node: NodeId,
) -> Result {
    if let Some(reference) = reference {
        reference.try_revise(|current| *current = Some(node))?;
        scope.on_cleanup(move || {
            let _ = reference.try_revise(|current| {
                if *current == Some(node) {
                    *current = None;
                }
            });
        })?;
    }
    Ok(())
}

/// Bounded substring highlighting that preserves original text and byte offsets.
pub struct Highlight {
    common: Common,
    content: String,
    queries: Vec<String>,
    ignore_ascii_case: bool,
    #[cfg(feature = "accent-matching")]
    ignore_accents: bool,
    whole_words: bool,
}
pub fn highlight() -> Highlight {
    Highlight {
        common: Common::default(),
        content: String::new(),
        queries: Vec::new(),
        ignore_ascii_case: false,
        #[cfg(feature = "accent-matching")]
        ignore_accents: false,
        whole_words: false,
    }
}
impl Highlight {
    document_methods!();
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = content.into();
        self
    }
    pub fn query(mut self, query: impl Into<String>) -> Self {
        if self.queries.len() <= 32 {
            self.queries.push(query.into());
        }
        self
    }
    /// Match ASCII letters in either case while preserving the original spelling.
    pub fn ignore_ascii_case(mut self, value: bool) -> Self {
        self.ignore_ascii_case = value;
        self
    }
    /// Compare letters without canonical combining marks while preserving the original text.
    #[cfg(feature = "accent-matching")]
    pub fn ignore_accents(mut self, value: bool) -> Self {
        self.ignore_accents = value;
        self
    }
    /// Require boundaries on both sides. Letters, numbers and underscores are word characters.
    pub fn whole_words(mut self, value: bool) -> Self {
        self.whole_words = value;
        self
    }
    pub fn queries(mut self, queries: impl IntoIterator<Item = String>) -> Self {
        extend_bounded(&mut self.queries, queries, 32);
        self
    }
}
impl Widget for Highlight {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.content.len() > 65536
            || self.queries.len() > 32
            || self.queries.iter().any(|q| q.is_empty() || q.len() > 256)
        {
            return Err(glory::render::Error::InvalidProps(
                "highlight requires <=64KiB text and <=32 nonempty <=256-byte queries",
            )
            .into());
        }
        let content = glory::render::normalize_text(&self.content, true);
        let queries = self
            .queries
            .iter()
            .map(|q| glory::render::normalize_text(q, true))
            .collect::<Vec<_>>();
        let (search, queries) = if self.ignore_ascii_case {
            (
                std::borrow::Cow::Owned(content.to_ascii_lowercase()),
                queries
                    .into_iter()
                    .map(|query| std::borrow::Cow::Owned(query.to_ascii_lowercase()))
                    .collect(),
            )
        } else {
            (std::borrow::Cow::Borrowed(content.as_ref()), queries)
        };
        #[cfg(feature = "accent-matching")]
        let ranges = if self.ignore_accents {
            let fold = |text: &str| {
                let (mut folded, offsets) = fold_accents(text);
                if self.ignore_ascii_case {
                    folded.make_ascii_lowercase();
                }
                (folded, offsets)
            };
            let (folded, offsets) = fold(&search);
            if folded.is_empty() {
                vec![(0, content.len(), false)]
            } else {
                let queries = queries
                    .iter()
                    .map(|query| fold(query).0)
                    .filter(|query| !query.is_empty())
                    .map(std::borrow::Cow::Owned)
                    .collect::<Vec<_>>();
                highlight_ranges(&folded, &queries, self.whole_words)?
                    .into_iter()
                    .map(|(start, end, marked)| (offsets[start], offsets[end], marked))
                    .collect()
            }
        } else {
            highlight_ranges(&search, &queries, self.whole_words)?
        };
        #[cfg(not(feature = "accent-matching"))]
        let ranges = highlight_ranges(&search, &queries, self.whole_words)?;
        let root = scope.create(Descriptor::new(Props::Group))?;
        let children = scope.child_in(root)?;
        for (start, end, marked) in ranges {
            let kind = if marked {
                TextKind::Mark
            } else {
                TextKind::Inline
            };
            let class = if marked {
                "sapid-highlight sapid-highlight-match"
            } else {
                "sapid-highlight sapid-highlight-text"
            };
            let base = if marked {
                inline_style(&self.common, kind)
            } else {
                Style::new()
            };
            let (classes, style) = self.common.appearance(scope, class, base);
            glory::ui::text()
                .class(classes)
                .style(style)
                .kind(kind)
                .content(content[start..end].to_string())
                .show_in(&children)?;
        }
        scope.retain(children)?;
        publish_reference(scope, self.common.node_ref, root)
    }
}
#[cfg(feature = "accent-matching")]
fn fold_accents(text: &str) -> (String, Vec<usize>) {
    use unicode_normalization::char::{decompose_canonical, is_combining_mark};
    let mut result = String::with_capacity(text.len());
    let mut offsets = vec![0];
    for (start, original) in text.char_indices() {
        let end = start + original.len_utf8();
        if is_combining_mark(original) {
            if offsets.len() > 1 {
                *offsets.last_mut().unwrap() = end;
            }
            continue;
        }
        let before = result.len();
        let mut had_mark = false;
        decompose_canonical(original, |c| {
            if is_combining_mark(c) {
                had_mark = true;
            } else {
                result.push(c);
            }
        });
        // Keep other decompositions, including Hangul syllables, as single original scalars.
        if !had_mark {
            result.truncate(before);
            result.push(original);
        }
        offsets.resize(result.len() + 1, end);
    }
    (result, offsets)
}

fn highlight_ranges(
    content: &str,
    queries: &[std::borrow::Cow<'_, str>],
    whole_words: bool,
) -> Result<Vec<(usize, usize, bool)>> {
    let mut ranges = Vec::new();
    let mut cursor = 0;
    let mut push = |start, end, marked| -> Result {
        if start == end {
            return Ok(());
        }
        if let Some((_, previous_end, previous_marked)) = ranges.last_mut()
            && *previous_end == start
            && *previous_marked == marked
        {
            *previous_end = end;
            return Ok(());
        }
        if ranges.len() == 1024 {
            return Err(
                glory::render::Error::InvalidProps("highlight exceeds 1024 text ranges").into(),
            );
        }
        ranges.push((start, end, marked));
        Ok(())
    };
    let find_next = |query: &str, mut from: usize| {
        let word = |ch: char| ch.is_alphanumeric() || ch == '_';
        while let Some(offset) = content[from..].find(query) {
            let start = from + offset;
            if !whole_words
                || (!content[..start].chars().next_back().is_some_and(word)
                    && !content[start + query.len()..]
                        .chars()
                        .next()
                        .is_some_and(word))
            {
                return Some(start);
            }
            from = start + content[start..].chars().next()?.len_utf8();
        }
        None
    };
    let mut candidates: Vec<_> = queries.iter().map(|q| find_next(q, 0)).collect();
    while cursor < content.len() {
        let next = queries
            .iter()
            .zip(&mut candidates)
            .filter_map(|(query, candidate)| {
                // A later match is still valid; an exhausted query stays exhausted.
                if candidate.is_some_and(|start| start < cursor) {
                    *candidate = find_next(query, cursor);
                }
                candidate.map(|start| (start, query.len()))
            })
            .min_by(|left, right| left.0.cmp(&right.0).then_with(|| right.1.cmp(&left.1)));
        let Some((start, len)) = next else {
            push(cursor, content.len(), false)?;
            break;
        };
        push(cursor, start, false)?;
        push(start, start + len, true)?;
        cursor = start + len;
    }
    if content.is_empty() {
        ranges.push((0, 0, false));
    }
    Ok(ranges)
}

/// A passive content row with a separate media, content and action region.
/// Use inside TextListItem for list membership; it never implies selection.
pub struct Item {
    common: Common,
    title: Option<Vary<String>>,
    description: Option<Vary<String>>,
    media: Children,
    children: Children,
    actions: Children,
}
pub fn item() -> Item {
    Item {
        common: Common::default(),
        title: None,
        description: None,
        media: ().into_children(),
        children: ().into_children(),
        actions: ().into_children(),
    }
}
impl Item {
    document_methods!();
    pub fn title(mut self, title: impl Into<Vary<String>>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn description(mut self, description: impl Into<Vary<String>>) -> Self {
        self.description = Some(description.into());
        self
    }
    pub fn media(mut self, children: impl IntoChildren) -> Self {
        self.media = children.into_children();
        self
    }
    pub fn fill(mut self, children: impl IntoChildren) -> Self {
        self.children = children.into_children();
        self
    }
    pub fn actions(mut self, children: impl IntoChildren) -> Self {
        self.actions = children.into_children();
        self
    }
}
impl Widget for Item {
    fn build(&mut self, scope: &Scope) -> Result {
        let base = Style::new()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Row)
            .gap(12.0)
            .padding(Edges::all(12.0));
        let mut body = glory::ui::view().class("sapid-item-content");
        if !self.common.unstyled {
            body = body.style(column(4.0).grow(1.0));
        }
        if let Some(title) = self.title.take() {
            let mut text = glory::ui::text().class("sapid-item-title").content(title);
            if !self.common.unstyled {
                text = text.style(self.common.theme.label(self.common.size));
            }
            body = body.fill(text);
        }
        if let Some(description) = self.description.take() {
            let mut text = glory::ui::text()
                .class("sapid-item-description")
                .kind(TextKind::Paragraph)
                .content(description);
            if !self.common.unstyled {
                text = text.style(self.common.theme.description(self.common.size));
            }
            body = body.fill(text);
        }
        body = body.fill(take(&mut self.children));
        configure!(self.common, glory::ui::view(), scope, "sapid-item", base)
            .fill(
                glory::ui::view()
                    .class("sapid-item-media")
                    .fill(take(&mut self.media)),
            )
            .fill(body)
            .fill(
                glory::ui::view()
                    .class("sapid-item-actions")
                    .fill(take(&mut self.actions)),
            )
            .show_in(scope)
    }
}

impl Default for Kbd {
    fn default() -> Self {
        kbd()
    }
}

impl Default for TextList {
    fn default() -> Self {
        text_list()
    }
}

impl Default for TextListItem {
    fn default() -> Self {
        text_list_item()
    }
}

impl Default for Blockquote {
    fn default() -> Self {
        blockquote()
    }
}

impl Default for DataList {
    fn default() -> Self {
        data_list()
    }
}

impl Default for DataListItem {
    fn default() -> Self {
        data_list_item()
    }
}

impl Default for Highlight {
    fn default() -> Self {
        highlight()
    }
}

impl Default for Item {
    fn default() -> Self {
        item()
    }
}
