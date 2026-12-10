//! Bounded application navigation; no router or transport is installed.
use crate::appearance::{Common, configure};
use crate::composite::{self, Callback, Observers};
use crate::state::Value;
use crate::{AnchorRequest, ContentPolicy};
use glory::render::{Current, Event, EventKind, Role, Semantics};
use glory::style::StylePatch;
use glory::style::{
    Align, Display, Edges, FlexDirection, FlexWrap, Justify, Length, Style, WhiteSpace,
};
use glory::ui::{Children, IntoChildren, Result, Widget};
use glory::{Scope, Vary};

pub const MAX_BREADCRUMB_ITEMS: usize = 128;
pub const MAX_PAGINATION_WINDOW_ITEMS: usize = 35;

macro_rules! navigation_methods {
    () => {
        pub fn theme(mut self, value: crate::Theme) -> Self {
            self.common.theme = value;
            self
        }
        pub fn size(mut self, value: crate::Size) -> Self {
            self.common.size = value;
            self
        }
        pub fn unstyled(mut self) -> Self {
            self.common.unstyled = true;
            self
        }
        pub fn class(mut self, value: impl Into<Vary<String>>) -> Self {
            self.common.class = value.into();
            self
        }
        pub fn style(mut self, value: impl Into<Vary<Style>>) -> Self {
            self.common.style = value.into();
            self
        }
        pub fn name(mut self, value: impl Into<Vary<String>>) -> Self {
            self.common.name = Some(value.into());
            self
        }
        pub fn node_ref(mut self, value: glory::Cage<Option<glory::render::NodeId>>) -> Self {
            self.common.node_ref = Some(value);
            self
        }
        pub fn on(mut self, kind: EventKind, callback: impl FnMut(Event) + 'static) -> Self {
            self.common
                .handlers
                .entry(kind)
                .or_default()
                .push(Box::new(callback));
            self
        }
    };
}
fn row() -> Style {
    Style::new()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Row)
        .gap(8.0)
        .align(Align::Center)
}
fn invalid(message: &'static str) -> glory::ui::Error {
    glory::render::Error::InvalidProps(message).into()
}
fn observers(common: &mut Common) -> Observers {
    Observers::new(
        common
            .handlers
            .remove(&EventKind::Activate)
            .unwrap_or_default(),
    )
}
fn attach(mut root: glory::ui::View, common: &mut Common, scope: &Scope) -> glory::ui::View {
    let owner = scope.id();
    for (kind, mut handlers) in std::mem::take(&mut common.handlers) {
        root = root.on(kind, move |event| {
            crate::appearance::observe(&mut handlers, owner, event)
        });
    }
    root
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageItem {
    Page(u64),
    Gap,
}

/// At most 35 entries, independent of total. Unknown totals expose only current.
pub fn pagination_window(
    page: u64,
    total: Option<u64>,
    siblings: u8,
    boundaries: u8,
) -> Result<Vec<PageItem>> {
    if page == 0
        || total.is_some_and(|total| total == 0 || page > total)
        || siblings > 8
        || boundaries > 8
    {
        return Err(invalid(
            "pagination needs positive bounded pages and windows <= 8",
        ));
    }
    let Some(total) = total else {
        return Ok(vec![PageItem::Page(page)]);
    };
    let mut result = Vec::with_capacity(MAX_PAGINATION_WINDOW_ITEMS);
    let mut last = 0_u64;
    let mut push = |first: u64, end: u64| {
        for value in first..=end {
            if value <= last {
                continue;
            }
            if last != 0 && value - last > 1 {
                result.push(PageItem::Gap);
            }
            result.push(PageItem::Page(value));
            last = value;
        }
    };
    let siblings = u64::from(siblings);
    let boundaries = u64::from(boundaries);
    let capacity = 2 * siblings + 2 * boundaries + 3;
    if total <= capacity {
        return Ok((1..=total).map(PageItem::Page).collect());
    }
    let edge_length = 2 * siblings + boundaries + 2;
    let mut start = page.saturating_sub(siblings).max(1);
    let mut end = page.saturating_add(siblings).min(total);
    if boundaries != 0 {
        if start <= boundaries + 2 {
            start = 1;
            end = edge_length;
        } else if end >= total - boundaries - 1 {
            start = total - edge_length + 1;
            end = total;
        }
    }
    push(1, boundaries);
    push(start, end);
    if boundaries != 0 {
        push(total - boundaries + 1, total);
    }
    Ok(result)
}

#[derive(Clone, PartialEq, Eq)]
struct PageState {
    page: u64,
    total: Option<u64>,
    has_next: bool,
}
pub struct Pagination {
    common: Common,
    key: String,
    page: Value<u64>,
    total: Vary<Option<u64>>,
    has_next: Vary<bool>,
    siblings: u8,
    boundaries: u8,
    with_controls: bool,
    with_edges: bool,
    start: u64,
    icons: Option<[crate::Icon; 4]>,
    href: Option<std::rc::Rc<dyn Fn(u64) -> String>>,
    change: Option<Box<dyn FnMut(u64)>>,
}
pub fn pagination(key: impl Into<String>) -> Pagination {
    Pagination {
        common: Common::default(),
        key: key.into(),
        page: Value {
            source: None,
            default: 1,
        },
        total: None.into(),
        has_next: false.into(),
        siblings: 1,
        boundaries: 1,
        with_controls: true,
        with_edges: true,
        start: 1,
        icons: None,
        href: None,
        change: None,
    }
}
impl Pagination {
    navigation_methods!();
    pub fn enabled(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.common.enabled = value.into();
        self
    }
    /// Render native links with destinations for each numbered and directional control.
    pub fn page_href(mut self, href: impl Fn(u64) -> String + 'static) -> Self {
        self.href = Some(std::rc::Rc::new(href));
        self
    }
    pub fn page(mut self, value: impl Into<Vary<u64>>) -> Self {
        self.page.source = Some(value.into());
        self
    }
    pub fn default_page(mut self, value: u64) -> Self {
        self.page.default = value;
        self
    }
    pub fn total(mut self, value: impl Into<Vary<Option<u64>>>) -> Self {
        self.total = value.into();
        self
    }
    pub fn has_next(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.has_next = value.into();
        self
    }
    /// Set the first numbered page, including the lower bound of navigation.
    pub fn start_value(mut self, start: u64) -> Self {
        self.start = start;
        if self.page.source.is_none() && self.page.default == 1 {
            self.page.default = start;
        }
        self
    }
    /// Set the first, previous, next and last control graphics, in that order.
    pub fn control_icons(mut self, icons: [crate::Icon; 4]) -> Self {
        self.icons = Some(icons);
        self
    }
    pub fn siblings(mut self, value: u8) -> Self {
        self.siblings = value;
        self
    }
    pub fn boundaries(mut self, value: u8) -> Self {
        self.boundaries = value;
        self
    }
    /// Show or omit the previous/next controls without changing the page window.
    pub fn with_controls(mut self, value: bool) -> Self {
        self.with_controls = value;
        self
    }
    /// Show or omit the first/last controls. Both control groups default to true.
    pub fn with_edges(mut self, value: bool) -> Self {
        self.with_edges = value;
        self
    }
    pub fn on_page_change(mut self, callback: impl FnMut(u64) + 'static) -> Self {
        self.change = Some(Box::new(callback));
        self
    }
}
impl Widget for Pagination {
    fn build(&mut self, scope: &Scope) -> Result {
        composite::id("pagination", &self.key, "root", "root")?;
        let control = std::mem::replace(
            &mut self.page,
            Value {
                source: None,
                default: 1,
            },
        )
        .mount(scope);
        let source = control.source.clone();
        let total = self.total.clone();
        let next = self.has_next.clone();
        let start = self.start;
        if start == 0 {
            return Err(invalid("pagination start must be positive"));
        }
        let siblings = self.siblings;
        let boundaries = self.boundaries;
        let page_items = move |state: &PageState| -> Result<Vec<PageItem>> {
            let offset = start - 1;
            let page = state
                .page
                .checked_sub(offset)
                .ok_or_else(|| invalid("page before pagination start"))?;
            let total = state
                .total
                .map(|end| {
                    end.checked_sub(offset)
                        .ok_or_else(|| invalid("total before pagination start"))
                })
                .transpose()?;
            let items = pagination_window(page, total, siblings, boundaries)?;
            Ok(items
                .into_iter()
                .map(|item| match item {
                    PageItem::Page(value) => PageItem::Page(value + offset),
                    PageItem::Gap => PageItem::Gap,
                })
                .collect())
        };
        let accepted = composite::validated(
            scope,
            &scope
                .bond(move || PageState {
                    page: source.get(),
                    total: total.get(),
                    has_next: next.get(),
                })
                .into(),
            move |state: &PageState| page_items(state).map(|_| ()),
        )?;
        let window = scope.bond(move || {
            let state = accepted.get();
            page_items(&state).expect("accepted pagination")
        });
        let callback = Callback::new(self.change.take());
        let observers = observers(&mut self.common);
        if self.common.name.is_none() {
            self.common.name = Some("Pagination".into());
        }
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-pagination",
            crate::appearance::merge(
                self.common.theme.label(self.common.size),
                row().flex_wrap(FlexWrap::Wrap),
            )
        )
        .role(Role::Navigation);
        let owner = scope.id();
        // Four directional controls and a fixed number of live numeric slots.
        for index in [0, 1]
            .into_iter()
            .chain(4..(MAX_PAGINATION_WINDOW_ITEMS + 4))
            .chain([2, 3])
        {
            if matches!(index, 0 | 3) && !self.with_edges
                || matches!(index, 1 | 2) && !self.with_controls
            {
                continue;
            }
            let slot = index.checked_sub(4);
            let label = scope.bond(move || match index {
                0 => "First page".to_owned(),
                1 => "Previous page".to_owned(),
                2 => "Next page".to_owned(),
                3 => "Last page".to_owned(),
                _ => match window.get().get(slot.unwrap()) {
                    Some(PageItem::Page(page)) => format!("Page {page}"),
                    _ => String::new(),
                },
            });
            let visible_label = scope.bond(move || match index {
                0 => "«".to_owned(),
                1 => "‹".to_owned(),
                2 => "›".to_owned(),
                3 => "»".to_owned(),
                _ => match window.get().get(slot.unwrap()) {
                    Some(PageItem::Page(page)) => page.to_string(),
                    _ => String::new(),
                },
            });
            let enabled = self.common.enabled.clone();
            let enabled = scope.bond(move || {
                let state = accepted.get();
                enabled.get()
                    && match index {
                        0 | 1 => state.page > start,
                        2 => {
                            state.page < u64::MAX
                                && state
                                    .total
                                    .map_or(state.has_next, |total| state.page < total)
                        }
                        3 => state.total.is_some_and(|total| state.page < total),
                        _ => matches!(window.get().get(slot.unwrap()), Some(PageItem::Page(_))),
                    }
            });
            let metadata = scope.bond(move || {
                composite::metadata(Semantics {
                    current: match slot.and_then(|slot| window.get().get(slot).copied()) {
                        Some(PageItem::Page(page)) if page == accepted.get().page => {
                            Some(Current::Page)
                        }
                        _ => None,
                    },
                    ..Default::default()
                })
            });
            let callback = callback.clone();
            let observers = observers.clone();
            let link_control = control.clone();
            let link_changed = callback.clone();
            let control = control.clone();
            let weak = scope.downgrade();
            let mut button = glory::ui::button()
                .label(visible_label)
                .name(label)
                .enabled(enabled)
                .semantics(metadata)
                .class("sapid-button sapid-page-button");
            if index < 4 && !self.common.unstyled {
                let side = (self
                    .common
                    .theme
                    .tokens
                    .control(self.common.size)
                    .min_height
                    * 0.5)
                    .round();
                let icon = if index < 2 {
                    crate::Icon::ChevronLeft
                } else {
                    crate::Icon::ChevronRight
                };
                let theme = self.common.theme.clone();
                let custom = self.icons.map(|icons| icons[index]);
                let icon = custom.unwrap_or(icon);
                let drawing = scope.bond(move || {
                    let mut shape = icon.drawing(if enabled.get() {
                        theme.foreground
                    } else {
                        theme.disabled_text
                    });
                    if matches!(index, 0 | 3) {
                        use glory::render::{GraphicPoint, PathCommand};
                        let x = if index == 0 { 5. } else { 19. };
                        shape.commands.extend([
                            PathCommand::Move(GraphicPoint::new(x, 5.)),
                            PathCommand::Line(GraphicPoint::new(x, 19.)),
                        ]);
                    }
                    shape
                });
                button = button.label("").fill(
                    glory::ui::graphic()
                        .class("sapid-page-chevron")
                        .drawing(drawing)
                        .style(
                            Style::new()
                                .width(Length::Px(side))
                                .height(Length::Px(side)),
                        ),
                );
            }
            if !self.common.unstyled {
                let theme = self.common.theme.clone();
                let size = self.common.size;
                button = button.style(scope.bond(move || {
                    let mut style = theme.control(size);
                    let side = theme.tokens.control(size).min_height;
                    style.apply_patch(StylePatch::MinWidth(Some(Length::Px(side))));
                    style.apply_patch(StylePatch::Shrink(Some(0.)));
                    style.apply_patch(StylePatch::Padding(Some(Edges {
                        left: 8.,
                        right: 8.,
                        top: 0.,
                        bottom: 0.,
                    })));
                    style.apply_patch(StylePatch::WhiteSpace(Some(WhiteSpace::NoWrap)));
                    style.apply_patch(StylePatch::Display(Some(Display::InlineFlex)));
                    style.apply_patch(StylePatch::Align(Some(Align::Center)));
                    style.apply_patch(StylePatch::Justify(Some(Justify::Center)));
                    if slot.and_then(|slot| window.get().get(slot).copied())
                        == Some(PageItem::Page(accepted.get().page))
                    {
                        style.apply_patch(StylePatch::Background(Some(theme.accent)));
                        style.apply_patch(StylePatch::Color(Some(theme.on_accent)));
                    }
                    style
                }));
            }
            button = button.on(EventKind::Activate, move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    if !enabled.try_get()? {
                        return Ok(());
                    }
                    let state = accepted.try_get()?;
                    let proposal = match index {
                        0 => Some(start),
                        1 => state.page.checked_sub(1),
                        2 => state.page.checked_add(1),
                        3 => state.total,
                        _ => match window.try_get()?.get(slot.unwrap()) {
                            Some(PageItem::Page(page)) => Some(*page),
                            _ => None,
                        },
                    };
                    if let Some(page) = proposal
                        && page != state.page
                    {
                        control.accept(&page)?;
                        callback.emit(owner, page);
                    }
                    if owner.is_alive() {
                        observers.emit(owner, event);
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                }
            });
            let button: Box<dyn Widget> = if let Some(href) = self.href.clone() {
                let next = scope.bond(move || {
                    let state = accepted.get();
                    match index {
                        0 => start,
                        1 => state.page.saturating_sub(1).max(start),
                        2 => state
                            .page
                            .saturating_add(1)
                            .min(state.total.unwrap_or(u64::MAX)),
                        3 => state.total.unwrap_or(state.page),
                        _ => match window.get().get(slot.unwrap()) {
                            Some(PageItem::Page(page)) => *page,
                            _ => state.page,
                        },
                    }
                });
                let href = scope.bond(move || href(next.get()));
                let link_meta = scope.bond(move || {
                    let mut meta = metadata.get().unwrap_or_default();
                    meta.disabled = !enabled.get();
                    meta.link_request = meta.disabled;
                    Some(meta)
                });
                Box::new(
                    glory::ui::link()
                        .class("sapid-page-link")
                        .name(label)
                        .label(visible_label)
                        .target(href)
                        .semantics(link_meta)
                        .on(EventKind::Activate, move |_| {
                            let page = next.get();
                            if enabled.get()
                                && accepted.get().page != page
                                && link_control.accept(&page).is_ok()
                            {
                                link_changed.emit(owner, page);
                            }
                        }),
                )
            } else {
                Box::new(button)
            };
            if let Some(slot) = slot {
                let visible =
                    scope.bond(move || matches!(window.get().get(slot), Some(PageItem::Page(_))));
                let gap = scope.bond(move || matches!(window.get().get(slot), Some(PageItem::Gap)));
                root = root.fill(
                    glory::ui::view()
                        .class("sapid-page-slot")
                        .fill((
                            glory::ui::view()
                                .semantics(scope.bond(move || {
                                    composite::metadata(Semantics {
                                        hidden: !visible.get(),
                                        ..Default::default()
                                    })
                                }))
                                .fill(button),
                            glory::ui::view()
                                .semantics(scope.bond(move || {
                                    composite::metadata(Semantics {
                                        hidden: !gap.get(),
                                        ..Default::default()
                                    })
                                }))
                                .fill(glory::ui::text().content("…")),
                        ))
                        .semantics(scope.bond(move || {
                            composite::metadata(Semantics {
                                hidden: window.get().get(slot).is_none(),
                                ..Default::default()
                            })
                        })),
                );
            } else {
                root = root.fill(button);
            }
        }
        attach(root, &mut self.common, scope).show_in(scope)
    }
}

pub struct BreadcrumbItem {
    key: String,
    label: Vary<String>,
    href: Option<Vary<String>>,
}
pub fn breadcrumb_item(key: impl Into<String>, label: impl Into<Vary<String>>) -> BreadcrumbItem {
    BreadcrumbItem {
        key: key.into(),
        label: label.into(),
        href: None,
    }
}
impl BreadcrumbItem {
    pub fn href(mut self, value: impl Into<Vary<String>>) -> Self {
        self.href = Some(value.into());
        self
    }
}
pub struct Breadcrumbs {
    common: Common,
    key: String,
    items: Vec<BreadcrumbItem>,
    current: Option<Vary<String>>,
    max_items: usize,
    expanded: Value<bool>,
    change: Option<Box<dyn FnMut(bool)>>,
    separator: Vary<String>,
    gap: f64,
}
pub fn breadcrumbs(key: impl Into<String>) -> Breadcrumbs {
    Breadcrumbs {
        common: Common::default(),
        key: key.into(),
        items: Vec::new(),
        current: None,
        max_items: 5,
        expanded: Value::default(),
        change: None,
        separator: "/".into(),
        gap: 8.,
    }
}
impl Breadcrumbs {
    navigation_methods!();
    pub fn separator(mut self, value: impl Into<Vary<String>>) -> Self {
        self.separator = value.into();
        self
    }
    pub fn gap(mut self, value: f64) -> Self {
        self.gap = value;
        self
    }
    pub fn items(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items = items.into_iter().take(MAX_BREADCRUMB_ITEMS + 1).collect();
        self
    }
    pub fn current(mut self, value: impl Into<Vary<String>>) -> Self {
        self.current = Some(value.into());
        self
    }
    pub fn max_items(mut self, value: usize) -> Self {
        self.max_items = value;
        self
    }
    pub fn expanded(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.expanded.source = Some(value.into());
        self
    }
    pub fn default_expanded(mut self, value: bool) -> Self {
        self.expanded.default = value;
        self
    }
    pub fn on_expanded_change(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.change = Some(Box::new(callback));
        self
    }
}
impl Widget for Breadcrumbs {
    fn build(&mut self, scope: &Scope) -> Result {
        if self.items.len() > MAX_BREADCRUMB_ITEMS
            || self.max_items < 2
            || !self.gap.is_finite()
            || self.gap < 0.
        {
            return Err(invalid(
                "breadcrumbs require <= 128 items and max_items >= 2",
            ));
        }
        let keys: Vec<_> = self.items.iter().map(|item| item.key.clone()).collect();
        composite::validate_keys(&keys)?;
        composite::id("breadcrumbs", &self.key, "root", "root")?;
        let focus_keys = keys.clone();
        let default = keys.last().cloned().unwrap_or_default();
        let current = composite::validated(
            scope,
            &self.current.take().unwrap_or_else(|| default.into()),
            move |value| {
                if value.is_empty() || keys.contains(value) {
                    Ok(())
                } else {
                    Err(invalid("unknown current breadcrumb"))
                }
            },
        )?;
        let control = std::mem::take(&mut self.expanded).mount(scope);
        let expanded = control.source.clone();
        let collapse = self.items.len() > self.max_items;
        let first_middle = 1;
        let last_middle = self.items.len().saturating_sub(self.max_items - 2);
        let trigger = scope.cage(None);
        let focused = scope.cage(None::<usize>);
        let callback = Callback::new(self.change.take());
        let observers = observers(&mut self.common);
        let owner = scope.id();
        if self.common.name.is_none() {
            self.common.name = Some("Breadcrumbs".into());
        }
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-breadcrumbs",
            self.common.theme.label(self.common.size)
        )
        .role(Role::Navigation);
        let list_style = row().gap(self.gap).flex_wrap(FlexWrap::Wrap);
        let mut list = glory::ui::view().role(Role::List).style(list_style);
        let gap = self.gap;
        for (index, item) in std::mem::take(&mut self.items).into_iter().enumerate() {
            if collapse && index == first_middle {
                let open = expanded.clone();
                let label = scope.bond(move || {
                    if open.get() {
                        "Collapse breadcrumb path"
                    } else {
                        "Expand breadcrumb path"
                    }
                    .to_owned()
                });
                let open = expanded.clone();
                let mut button = glory::ui::button()
                    .label("…")
                    .name(label)
                    .node_ref(trigger)
                    .class("sapid-button sapid-breadcrumb-expand")
                    .semantics(scope.bond(move || {
                        composite::metadata(Semantics {
                            expanded: Some(open.get()),
                            ..Default::default()
                        })
                    }));
                if !self.common.unstyled {
                    button = button.style(self.common.theme.control(self.common.size));
                }
                let control = control.clone();
                let callback = callback.clone();
                let observers = observers.clone();
                let weak = scope.downgrade();
                button = button.on(EventKind::Activate, move |event| {
                    let Some(scope) = weak.upgrade() else { return };
                    let result = (|| -> Result {
                        let next = !control.source.try_get()?;
                        control.accept(&next)?;
                        callback.emit(owner, next);
                        if owner.is_alive() {
                            observers.emit(owner, event);
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        scope.report_error(error);
                    }
                });
                list = list.fill(
                    glory::ui::view()
                        .role(Role::ListItem)
                        .style(row().gap(gap))
                        .fill((
                            glory::ui::text()
                                .class("sapid-breadcrumb-separator")
                                .content(self.separator.clone()),
                            button,
                        )),
                );
            }
            let middle = collapse && (first_middle..last_middle).contains(&index);
            let key = item.key;
            let key_for_current = key.clone();
            let state =
                scope.bond(move || (current.get() == key_for_current).then_some(Current::Page));
            let open = expanded.clone();
            let visible = scope.bond(move || !middle || open.get() || current.get() == key);
            let mut shell = glory::ui::view()
                .role(Role::ListItem)
                .style(row().gap(gap))
                .semantics(scope.bond(move || {
                    composite::metadata(Semantics {
                        hidden: !visible.get(),
                        ..Default::default()
                    })
                }))
                .on(EventKind::FocusWithin, move |event| {
                    if let Event::FocusWithin { focused: value, .. } = event {
                        focused.revise(|old| {
                            if value {
                                *old = Some(index)
                            } else if *old == Some(index) {
                                *old = None
                            }
                        });
                    }
                });
            if index > 0 {
                shell = shell.fill(
                    glory::ui::text()
                        .class("sapid-breadcrumb-separator")
                        .content(self.separator.clone())
                        .style(Style::new().color(self.common.theme.muted)),
                );
            }
            shell =
                if let Some(href) = item.href {
                    let mut link = crate::anchor()
                        .href(href)
                        .label(item.label)
                        .current(state)
                        .theme(self.common.theme.clone())
                        .size(self.common.size);
                    if self.common.unstyled {
                        link = link.unstyled();
                    }
                    shell.fill(link)
                } else {
                    shell.fill(glory::ui::text().content(item.label).semantics(scope.bond(
                        move || {
                            composite::metadata(Semantics {
                                current: state.get(),
                                ..Default::default()
                            })
                        },
                    )))
                };
            list = list.fill(shell);
        }
        let open = expanded;
        let weak = scope.downgrade();
        scope.effect(move || {
            let Some(scope) = weak.upgrade() else { return };
            if !open.get()
                && focused.get().is_some_and(|index| {
                    (first_middle..last_middle).contains(&index)
                        && focus_keys[index] != current.get()
                })
            {
                focused.revise(|value| *value = None);
                if let Err(error) = composite::focus(&scope, trigger) {
                    scope.report_error(error);
                }
            }
        });
        root = root.fill(list);
        attach(root, &mut self.common, scope).show_in(scope)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavLinkVariant {
    #[default]
    Light,
    Filled,
    Subtle,
}
pub struct NavLink {
    common: Common,
    key: String,
    href: Vary<String>,
    label: Vary<String>,
    current: Vary<bool>,
    highlighted: Vary<bool>,
    expanded: Value<bool>,
    change: Option<Box<dyn FnMut(bool)>>,
    navigate: Option<Box<dyn FnMut(AnchorRequest)>>,
    children: Option<composite::Factory>,
    policy: ContentPolicy,
    description: Vary<String>,
    left: Option<Children>,
    right: Option<Children>,
    variant: NavLinkVariant,
}
pub fn nav_link(key: impl Into<String>) -> NavLink {
    NavLink {
        common: Common::default(),
        key: key.into(),
        href: "".into(),
        label: "".into(),
        current: false.into(),
        highlighted: false.into(),
        expanded: Value::default(),
        change: None,
        navigate: None,
        children: None,
        policy: ContentPolicy::Unmount,
        description: "".into(),
        left: None,
        right: None,
        variant: NavLinkVariant::Light,
    }
}
impl NavLink {
    navigation_methods!();
    pub fn description(mut self, value: impl Into<Vary<String>>) -> Self {
        self.description = value.into();
        self
    }
    pub fn left_section(mut self, value: impl IntoChildren) -> Self {
        self.left = Some(value.into_children());
        self
    }
    pub fn right_section(mut self, value: impl IntoChildren) -> Self {
        self.right = Some(value.into_children());
        self
    }
    pub fn variant(mut self, value: NavLinkVariant) -> Self {
        self.variant = value;
        self
    }
    pub fn href(mut self, value: impl Into<Vary<String>>) -> Self {
        self.href = value.into();
        self
    }
    pub fn label(mut self, value: impl Into<Vary<String>>) -> Self {
        self.label = value.into();
        self
    }
    pub fn current(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.current = value.into();
        self
    }
    /// Presentation only. This does not claim selection or browser visit state.
    pub fn highlighted(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.highlighted = value.into();
        self
    }
    pub fn expanded(mut self, value: impl Into<Vary<bool>>) -> Self {
        self.expanded.source = Some(value.into());
        self
    }
    pub fn default_expanded(mut self, value: bool) -> Self {
        self.expanded.default = value;
        self
    }
    pub fn on_expanded_change(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.change = Some(Box::new(callback));
        self
    }
    pub fn on_navigate(mut self, callback: impl FnMut(AnchorRequest) + 'static) -> Self {
        self.navigate = Some(Box::new(callback));
        self
    }
    pub fn children<W: IntoChildren + 'static>(
        mut self,
        mut factory: impl FnMut() -> W + 'static,
    ) -> Self {
        self.children = Some(Box::new(move || {
            Box::new(glory::ui::group().fill(factory()))
        }));
        self
    }
    pub fn content_policy(mut self, value: ContentPolicy) -> Self {
        self.policy = value;
        self
    }
}
impl Widget for NavLink {
    fn build(&mut self, scope: &Scope) -> Result {
        let link_id = composite::id("nav", &self.key, "link", "link")?;
        let panel_id = composite::id("nav", &self.key, "panel", "panel")?;
        let trigger = scope.cage(None);
        let control = std::mem::take(&mut self.expanded).mount(scope);
        let open = control.source.clone();
        let current = self.current.clone();
        let observers = observers(&mut self.common);
        let owner = scope.id();
        let link_observers = observers.clone();
        let mut link = crate::anchor()
            .href(self.href.clone())
            .label(self.label.clone())
            .semantic_id(link_id.clone())
            .current(scope.bond(move || current.get().then_some(Current::Page)))
            .theme(self.common.theme.clone())
            .size(self.common.size);
        link = link.on(EventKind::Activate, move |event| {
            link_observers.emit(owner, event)
        });
        if self.common.unstyled {
            link = link.unstyled();
        }
        if let Some(callback) = self.navigate.take() {
            link = link.on_navigate(callback);
        }
        if self.left.is_some()
            || self.right.is_some()
            || self.description.is_reactive()
            || !self.description.try_get()?.is_empty()
        {
            link = link.fill(
                glory::ui::view().style(row()).fill((
                    glory::ui::group().fill(self.left.take().unwrap_or_else(|| ().into_children())),
                    glory::ui::view()
                        .class("sapid-nav-labels")
                        .style(
                            Style::new()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.)
                                .grow(1.)
                                .min_width(Length::Px(0.)),
                        )
                        .fill((
                            glory::ui::text().content(self.label.clone()),
                            glory::ui::text()
                                .class("sapid-nav-description")
                                .content(self.description.clone())
                                .style(self.common.theme.description(self.common.size)),
                        )),
                    glory::ui::group()
                        .fill(self.right.take().unwrap_or_else(|| ().into_children())),
                )),
            );
        }
        let highlight = self.highlighted.clone();
        let current = self.current.clone();
        let theme = self.common.theme.clone();
        let unstyled = self.common.unstyled;
        let variant = self.variant;
        let style = scope.bond(move || {
            if unstyled {
                return Style::new();
            }
            let active = highlight.get() || current.get();
            let mut style = Style::new()
                .display(Display::Block)
                .padding(Edges::all(10.))
                .radius(theme.radius)
                .grow(1.)
                .min_width(Length::Px(0.))
                .color(theme.foreground);
            if active {
                style.apply_patch(StylePatch::Color(Some(
                    if variant == NavLinkVariant::Filled {
                        theme.on_accent
                    } else {
                        theme.accent_text
                    },
                )));
                style.apply_patch(StylePatch::Background(match variant {
                    NavLinkVariant::Filled => Some(theme.accent),
                    NavLinkVariant::Light => Some(theme.accent_soft),
                    NavLinkVariant::Subtle => None,
                }));
            }
            style
        });
        let mut root = configure!(
            self.common,
            glory::ui::view(),
            scope,
            "sapid-nav-link",
            Style::new()
        );
        let mut header = glory::ui::view()
            .class("sapid-nav-header")
            .style(row().gap(4.))
            .fill(link.style(style));
        if let Some(factory) = self.children.take() {
            let callback = Callback::new(self.change.take());
            let expanded = open.clone();
            let panel = panel_id.clone();
            let label = self.label.clone();
            let label_open = open.clone();
            let icon_open = open.clone();
            let mut button = glory::ui::button()
                .node_ref(trigger)
                .class("sapid-button sapid-nav-expand")
                .label(scope.bond(move || {
                    if icon_open.get() {
                        "⌄".to_owned()
                    } else {
                        "›".to_owned()
                    }
                }))
                .name(scope.bond(move || {
                    format!(
                        "{} {}",
                        if label_open.get() {
                            "Collapse"
                        } else {
                            "Expand"
                        },
                        label.get()
                    )
                }))
                .semantics(scope.bond(move || {
                    composite::metadata(Semantics {
                        controls: Some(panel.clone()),
                        expanded: Some(expanded.get()),
                        ..Default::default()
                    })
                }));
            if !self.common.unstyled {
                let side = self
                    .common
                    .theme
                    .tokens
                    .control(self.common.size)
                    .min_height;
                button = button.style(
                    self.common
                        .theme
                        .control(self.common.size)
                        .width(Length::Px(side))
                        .padding(Edges::all(0.))
                        .shrink(0.),
                );
            }
            let weak = scope.downgrade();
            button = button.on(EventKind::Activate, move |event| {
                let Some(scope) = weak.upgrade() else { return };
                let result = (|| -> Result {
                    let next = !control.source.try_get()?;
                    control.accept(&next)?;
                    callback.emit(owner, next);
                    if owner.is_alive() {
                        observers.emit(owner, event);
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    scope.report_error(error);
                }
            });
            header = header.fill(button);
            root = root.fill((
                header,
                composite::Panel {
                    id: panel_id,
                    label: link_id,
                    role: None,
                    open,
                    trigger,
                    restore: None,
                    reference: None,
                    factory: Some(factory),
                    policy: self.policy,
                    class: "sapid-nav-children",
                    unstyled: self.common.unstyled,
                },
            ));
        } else {
            root = root.fill(header);
        }
        attach(root, &mut self.common, scope).show_in(scope)
    }
}
