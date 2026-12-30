#[path = "../../../rookery/examples/album.rs"]
#[expect(
    dead_code,
    reason = "the portrait builds the screen without going through main"
)]
mod album;
mod badges;
#[path = "../../src/components/mod.rs"]
mod components;
mod documentation;
mod files;
#[path = "../../src/image_page.rs"]
mod image_page;
mod image_viewer;
mod marks;
#[path = "../../src/motions/mod.rs"]
mod motions;
mod no_image;
mod stopwatch;
mod strips;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Entity, Focusable, HeadlessAppContext, IntoElement,
    Keystroke, MouseMoveEvent, ParentElement, Pixels, PlatformInput, Point, Render, Styled, Window,
    div, point, px, size,
};
use image::RgbaImage;
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{
    Button, Captions, Contrast, Dialog, Icon, IconButton, Intent, MenuAnchor, MenuCommand,
    MenuEntry, Mosaic, Motion, Notice, Notices, PopupMenu, Selection, State, TextField, ThemeExt,
    ThumbnailRow, ViewMode, init, set_contrast, set_motion, to_hsla,
};

use badges::ManyBadgedTiles;
use components::{Components, Example, Subject};
use marks::Marks;
use motions::Motions;
use motions::photos::{Birds, LivingBird};
use no_image::MixedFiles;

const PORTRAITS_FLAG: &str = "--portraits";
const DOCUMENT_FLAG: &str = "--document";
const TIME_FLAG: &str = "--time";
const TIME_VIEWER_FLAG: &str = "--time-viewer";
const UNTIL_TOOLTIP: Duration = Duration::from_secs(6);
const OVER_JABIRU: [InputStep; 1] = [InputStep::Hover(point(px(260.0), px(230.0)))];
const RESTING_ON_JABIRU: [InputStep; 3] = [
    InputStep::Hover(point(px(260.0), px(230.0))),
    InputStep::Wait(Duration::from_secs(1)),
    InputStep::Wait(Duration::from_secs(1)),
];
const TYPE_SA: [InputStep; 4] = [
    InputStep::PressKey("s"),
    InputStep::PressKey("a"),
    InputStep::PressKey("down"),
    InputStep::PressKey("down"),
];
const MODES: [(ColorMode, &str); 2] = [(ColorMode::Light, "light"), (ColorMode::Dark, "dark")];

struct Background {
    content: AnyView,
}

impl Render for Background {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(to_hsla(cx.theme().background.panel))
            .child(self.content.clone())
    }
}

fn with_menu(window: &mut Window, cx: &mut App) -> AnyView {
    let entries: [MenuEntry; 4] = [
        MenuCommand::new("Open").shortcut("↩").into(),
        MenuCommand::new("Favorite").checked(State::Active).into(),
        MenuEntry::Divider,
        MenuCommand::new("Delete")
            .icon(Icon::Trash)
            .intent(Intent::Destructive)
            .into(),
    ];
    let menu = cx.new(|cx| PopupMenu::new("Actions", entries, cx));
    menu.update(cx, |menu, cx| menu.open(window, cx));
    let anchor = cx.new(|_| Anchor { menu: menu.clone() });
    anchor.into()
}

struct Anchor {
    menu: Entity<PopupMenu>,
}

impl Render for Anchor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(space::S24)).child(MenuAnchor::new(
            Button::new("actions", "Actions"),
            &self.menu,
        ))
    }
}

fn with_dialog(window: &mut Window, cx: &mut App) -> AnyView {
    let name = cx.new(|cx| TextField::new("Folder name", cx).with_text("Pantanal", cx));
    let first_focus = name.focus_handle(cx);
    let dialog = cx.new(|cx| {
        Dialog::new(
            "Create a folder?",
            "It appears in the sidebar.",
            "Create",
            cx,
        )
        .content(name, Some(first_focus))
    });
    dialog.update(cx, |dialog, cx| dialog.open(window, cx));
    dialog.into()
}

fn with_modal(window: &mut Window, cx: &mut App) -> AnyView {
    let modal = components::chooser::chooser(cx);
    modal.update(cx, |modal, cx| modal.open(window, cx));
    modal.into()
}

fn with_more_contrast(_: &mut Window, cx: &mut App) -> AnyView {
    set_contrast(cx, Contrast::Increased);
    cx.new(Example::new).into()
}

fn with_suggestions(window: &mut Window, cx: &mut App) -> AnyView {
    let bird = components::writing::bird_field(window, cx);
    bird.focus_handle(cx).focus(window, cx);
    cx.new(|_| Column {
        content: bird.into(),
    })
    .into()
}

struct Column {
    content: AnyView,
}

impl Render for Column {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(space::S24))
            .child(div().w(px(240.0)).child(self.content.clone()))
    }
}

fn with_birds(window: &mut Window, cx: &mut App, view: ViewMode) -> AnyView {
    let mosaic = cx.new(|cx| {
        let mut mosaic = Mosaic::new(Birds::new(0..18), cx);
        mosaic.show_captions(Captions::Visible, cx);
        mosaic.set_view(view, cx);
        mosaic.set_selection(Selection::from_range(1..3), cx);
        mosaic
    });
    mosaic.focus_handle(cx).focus(window, cx);
    mosaic.into()
}

fn with_badges(window: &mut Window, cx: &mut App) -> AnyView {
    let mosaic = cx.new(|cx| {
        let mut mosaic = Mosaic::new(ManyBadgedTiles::new(18), cx).with_actions(|_, _| {
            vec![
                IconButton::new("favorite", Icon::Star, "Favorite"),
                IconButton::new("more", Icon::Options, "More actions"),
            ]
        });
        mosaic.show_captions(Captions::Visible, cx);
        mosaic.set_selection(Selection::only(1), cx);
        mosaic
    });
    mosaic.focus_handle(cx).focus(window, cx);
    mosaic.into()
}

fn with_live_cards(_: &mut Window, cx: &mut App) -> AnyView {
    set_motion(cx, Motion::Full);
    cx.new(|cx| {
        let mut mosaic =
            Mosaic::new(ManyBadgedTiles::new(18), cx).with_live_cards(LivingBird::on_card);
        mosaic.set_selection(Selection::only(1), cx);
        mosaic
    })
    .into()
}

fn with_icons(window: &mut Window, cx: &mut App, view: ViewMode) -> AnyView {
    let mosaic = cx.new(|cx| {
        let mut mosaic = Mosaic::new(MixedFiles::new(18), cx);
        mosaic.show_captions(Captions::Visible, cx);
        mosaic.set_view(view, cx);
        mosaic.set_selection(Selection::only(3), cx);
        mosaic
    });
    mosaic.focus_handle(cx).focus(window, cx);
    mosaic.into()
}

fn with_columns(window: &mut Window, cx: &mut App) -> AnyView {
    let mosaic = cx.new(|cx| {
        let mut mosaic = Mosaic::new(ManyBadgedTiles::new(18), cx);
        mosaic.show_columns(badges::columns(), cx);
        mosaic.set_view(ViewMode::List, cx);
        mosaic.set_selection(Selection::from_range(1..3), cx);
        mosaic
    });
    mosaic.focus_handle(cx).focus(window, cx);
    mosaic.into()
}

fn with_thumbnails(_window: &mut Window, cx: &mut App) -> AnyView {
    let row = cx.new(|cx| ThumbnailRow::new(MixedFiles::new(18), 8, cx));
    cx.new(|_| Margins {
        content: row.into(),
    })
    .into()
}

struct Margins {
    content: AnyView,
}

impl Render for Margins {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p(px(space::S12)).child(self.content.clone())
    }
}

fn with_notice(window: &mut Window, cx: &mut App) -> AnyView {
    let notices = cx.new(Notices::new);
    notices.update(cx, |notices, cx| {
        let notice = Notice::progress("Importing 120 of 300.", 0.4).offer("Stop", |_, _| {});
        notices.show(notice, window, cx);
    });
    notices.into()
}

fn headless_context() -> HeadlessAppContext {
    let text_system = gpui_platform::current_platform(true).text_system();
    HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    })
}

fn save_portraits(
    folder: &Path,
    name: &str,
    size: (f32, f32),
    build: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) {
    for (image, suffix) in capture(size, build) {
        image
            .save(folder.join(format!("{name}-{suffix}.png")))
            .expect("the temporary folder is writable");
    }
}

fn capture(
    size: (f32, f32),
    build: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) -> Vec<(RgbaImage, &'static str)> {
    capture_after(size, &[], build)
}

#[derive(Clone, Copy)]
enum InputStep {
    Hover(Point<Pixels>),
    PressKey(&'static str),
    Wait(Duration),
}

impl InputStep {
    fn perform(self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Hover(position) => {
                let mouse_move = MouseMoveEvent {
                    position,
                    ..MouseMoveEvent::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(mouse_move), cx);
            }
            Self::PressKey(key) => {
                let key = Keystroke::parse(key).expect("known key");
                window.dispatch_keystroke(key, cx);
            }
            Self::Wait(_) => window.refresh(),
        }
    }
}

fn capture_after(
    (width, height): (f32, f32),
    steps: &[InputStep],
    build: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) -> Vec<(RgbaImage, &'static str)> {
    let mut cx = headless_context();
    MODES
        .into_iter()
        .map(|(mode, suffix)| {
            cx.update(|cx| {
                init(cx, Brand::NEUTRAL, mode).expect("the fonts come with the package");
                set_contrast(cx, Contrast::Standard);
                set_motion(cx, Motion::Reduced);
            });
            let window = cx
                .open_window(size(px(width), px(height)), |window, cx| {
                    let content = build(window, cx);
                    cx.new(|_| Background { content })
                })
                .expect("the headless window opens");
            cx.run_until_parked();
            cx.advance_clock(UNTIL_TOOLTIP);
            cx.run_until_parked();
            for step in steps {
                if let InputStep::Wait(time) = step {
                    cx.advance_clock(*time);
                }
                cx.update_window(window.into(), |_, window, cx| step.perform(window, cx))
                    .expect("the headless window is open");
                cx.run_until_parked();
            }
            let image = cx.capture_screenshot(window.into()).expect("the GPU draws");
            (image, suffix)
        })
        .collect()
}

fn main() {
    if std::env::args().any(|argument| argument == TIME_FLAG) {
        return stopwatch::run_timings();
    }
    if std::env::args().any(|argument| argument == TIME_VIEWER_FLAG) {
        return image_viewer::run_timings();
    }
    if std::env::args().any(|argument| argument == DOCUMENT_FLAG) {
        return documentation::illustrate();
    }
    if !std::env::args().any(|argument| argument == PORTRAITS_FLAG) {
        return println!(
            "to see the components as pictures: cargo test --test portraits -- {PORTRAITS_FLAG}"
        );
    }
    let folder: PathBuf = std::env::temp_dir().join("rookery-gallery/portraits");
    std::fs::create_dir_all(&folder).expect("the temporary folder is writable");
    save_portraits(&folder, "components", (1100.0, 2240.0), |window, cx| {
        cx.new(|cx| Components::new(Subject::ALL, window, cx))
            .into()
    });
    save_portraits(&folder, "motions", (1160.0, 3240.0), |window, cx| {
        Motions::new(window, cx).into()
    });
    save_portraits(&folder, "marks", (320.0, 192.0), |_, cx| {
        cx.new(|_| Marks).into()
    });
    save_portraits(&folder, "menu", (320.0, 240.0), with_menu);
    save_portraits(&folder, "dialog", (640.0, 320.0), with_dialog);
    save_portraits(&folder, "modal", (672.0, 480.0), with_modal);
    save_portraits(&folder, "notice", (640.0, 120.0), with_notice);
    save_portraits(&folder, "captions", (640.0, 480.0), |window, cx| {
        with_birds(window, cx, ViewMode::Mosaic)
    });
    for (image, suffix) in capture_after((320.0, 320.0), &TYPE_SA, with_suggestions) {
        image
            .save(folder.join(format!("sugestoes-{suffix}.png")))
            .expect("the temporary folder is writable");
    }
    for (image, suffix) in capture_after((640.0, 480.0), &OVER_JABIRU, with_badges) {
        image
            .save(folder.join(format!("selos-{suffix}.png")))
            .expect("the temporary folder is writable");
    }
    for (image, suffix) in capture_after((640.0, 480.0), &RESTING_ON_JABIRU, with_live_cards) {
        image
            .save(folder.join(format!("live-{suffix}.png")))
            .expect("the temporary folder is writable");
    }
    save_portraits(&folder, "grid", (640.0, 480.0), |window, cx| {
        with_birds(window, cx, ViewMode::Grid)
    });
    save_portraits(&folder, "list", (640.0, 320.0), |window, cx| {
        with_birds(window, cx, ViewMode::List)
    });
    for (name, view) in [
        ("icons-mosaic", ViewMode::Mosaic),
        ("icons-grid", ViewMode::Grid),
        ("icons-list", ViewMode::List),
    ] {
        save_portraits(&folder, name, (640.0, 480.0), move |window, cx| {
            with_icons(window, cx, view)
        });
    }
    save_portraits(&folder, "thumbnails", (992.0, 88.0), with_thumbnails);
    save_portraits(&folder, "columns", (640.0, 320.0), with_columns);
    save_portraits(&folder, "columns-narrow", (400.0, 320.0), with_columns);
    for (name, width) in [("wide", 1180.0), ("medium", 840.0), ("compact", 400.0)] {
        save_portraits(&folder, name, (width, 420.0), |_, cx| {
            cx.new(Example::new).into()
        });
    }
    save_portraits(&folder, "contrast", (1180.0, 420.0), with_more_contrast);
    for (name, zoom) in image_viewer::ZOOMS {
        for (image, suffix) in image_viewer::capture(zoom) {
            image
                .save(folder.join(format!("{name}-{suffix}.png")))
                .expect("the temporary folder is writable");
        }
    }
    strips::take_strips(&folder);
    println!("portraits in {}", folder.display());
}
