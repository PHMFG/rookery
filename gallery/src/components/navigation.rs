use gpui::{AnyElement, Context, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_tokens::{radius, space};
use rookery_ui::{
    Breadcrumbs, GroupTitle, Icon, NavItem, SidebarLevel, State, Tabs, ThemeExt, scaled, to_hsla,
};

use super::{group, row, with_width};

#[derive(Default)]
pub(super) struct Navigation {
    tab: usize,
    item: usize,
}

const ITEMS: [(&str, Icon, &str, SidebarLevel); 4] = [
    ("Library", Icon::Library, "12,480", SidebarLevel::First),
    ("Inbox", Icon::Inbox, "8", SidebarLevel::First),
    ("Trips", Icon::Folder, "312", SidebarLevel::First),
    ("Pantanal", Icon::Folder, "96", SidebarLevel::Second),
];

impl Navigation {
    fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let items: Vec<NavItem> = ITEMS
            .into_iter()
            .enumerate()
            .map(|(index, (name, icon, count, level))| {
                NavItem::new(("item", index), icon, name)
                    .count(count)
                    .level(level)
                    .state(State::from(self.item == index))
                    .on_click(cx.listener(move |navigation, _, _, cx| {
                        navigation.item = index;
                        cx.notify();
                    }))
            })
            .collect();
        let chrome = div()
            .p(scaled(space::S8))
            .rounded(scaled(radius::PANEL))
            .bg(to_hsla(cx.theme().chrome.background))
            .flex()
            .flex_col()
            .gap(scaled(space::S2))
            .child(GroupTitle::new("Folders").on(rookery_ui::Host::Chrome))
            .children(items);
        with_width(chrome)
    }

    fn tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        Tabs::new("tabs", "Parts of the item", self.tab)
            .tab("General")
            .tab("Notes")
            .tab("History")
            .on_choose(cx.processor(|navigation, new, _, cx| {
                navigation.tab = new;
                cx.notify();
            }))
            .into_any_element()
    }
}

fn breadcrumbs() -> Vec<AnyElement> {
    vec![
        Breadcrumbs::new("short", "Pantanal")
            .ancestor("Trips", |_, _| {})
            .into_any_element(),
        Breadcrumbs::new("long", "Birds")
            .ancestor("Library", |_, _| {})
            .ancestor("Trips", |_, _| {})
            .ancestor("Pantanal", |_, _| {})
            .into_any_element(),
    ]
}

impl Render for Navigation {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        group(vec![
            row("Navigation item", vec![self.sidebar(cx)]),
            row("Tab", vec![self.tabs(cx)]),
            row("Breadcrumbs", breadcrumbs()),
        ])
    }
}
