use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    Breakpoint, ColumnState, EmptyState, GroupTitle, Host, Icon, IconButton, NavItem, Overlay,
    Plate, PropertyRow, SearchBox, State, WindowFrame,
};

pub(crate) struct Example {
    search_box: Entity<SearchBox>,
    overlay: Overlay,
    sidebar: ColumnState,
    details: ColumnState,
}

impl Example {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            search_box: cx.new(|cx| SearchBox::new("Search", cx)),
            overlay: Overlay::Nothing,
            sidebar: ColumnState::Open,
            details: ColumnState::Open,
        }
    }

    fn shows_plate(&self, breakpoint: Breakpoint) -> bool {
        match breakpoint {
            Breakpoint::Compact => true,
            Breakpoint::Narrow => self.overlay == Overlay::Sidebar,
            Breakpoint::Medium | Breakpoint::Wide => self.sidebar == ColumnState::Open,
        }
    }

    fn show(&mut self, column: Overlay, cx: &mut Context<Self>) {
        self.overlay = if self.overlay == column {
            Overlay::Nothing
        } else {
            column
        };
        cx.notify();
    }
}

impl Render for Example {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let example = cx.entity();
        let breakpoint = Breakpoint::from_width(window.viewport_size().width);
        let mut plate =
            Plate::new("gallery").action(IconButton::new("new", Icon::Plus, "New").on(Host::Plate));
        let sidebar_button = IconButton::new("sidebar", Icon::Sidebar, "Sidebar").on_click(
            cx.listener(move |example, _, _, cx| {
                if breakpoint < Breakpoint::Medium {
                    example.show(Overlay::Sidebar, cx);
                } else {
                    example.sidebar = example.sidebar.toggled();
                    cx.notify();
                }
            }),
        );
        let mut in_toolbar = None;
        if self.shows_plate(breakpoint) {
            plate = plate.in_corner(sidebar_button.on(Host::Plate));
        } else {
            in_toolbar = Some(sidebar_button);
        }
        let content = div()
            .size_full()
            .flex()
            .justify_center()
            .child(EmptyState::new(
                Icon::Mosaic,
                "Content goes here",
                "The window frame changes with the width of the window.",
            ));
        let mut window_frame = WindowFrame::new(plate, content)
            .overlay(self.overlay)
            .sidebar_column(self.sidebar)
            .inspector_column(self.details)
            .in_sidebar(GroupTitle::new("Library").on(Host::Chrome))
            .in_sidebar(
                NavItem::new("all", Icon::Library, "All")
                    .count("300")
                    .state(State::Active),
            )
            .in_sidebar(NavItem::new("inbox", Icon::Inbox, "Inbox").count("8"))
            .inspector(PropertyRow::new("format", "Format", "JPG"))
            .on_collapse(move |_, cx| {
                example.update(cx, |example, cx| example.show(Overlay::Nothing, cx));
            });
        if let Some(button) = in_toolbar {
            window_frame = window_frame.tool(button);
        }
        window_frame = window_frame.tool(self.search_box.clone());
        window_frame.tool(
            IconButton::new("details", Icon::Info, "Details").on_click(cx.listener(
                move |example, _, _, cx| {
                    if breakpoint < Breakpoint::Wide {
                        example.show(Overlay::Inspector, cx);
                    } else {
                        example.details = example.details.toggled();
                        cx.notify();
                    }
                },
            )),
        )
    }
}
