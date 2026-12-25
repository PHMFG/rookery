use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Task, TitlebarOptions, WeakEntity, Window, WindowBounds, WindowOptions,
    div, px, size,
};
use rookery_cli::pluralize;
use rookery_store::{Error, Reader};
use rookery_tokens::{Brand, ColorMode, space, text};
use rookery_ui::{
    Backdrop, Button, EmptyState, Icon, IconButton, Label, ListColumn, Mosaic, SearchBox, Searched,
    SegmentedControl, Slider, Stage, State, Tabs, ThemeExt, TileSource, init, set_color_mode,
};

use crate::components::{Components, Example, Subject};
use crate::image_page::ImagePage;
use crate::motions::Motions;
use crate::shelf::Shelf;
use crate::{Invocation, measurement};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 800.0;
const SEARCH_BOX_WIDTH: f32 = 280.0;
const SLIDER_WIDTH: f32 = 96.0;
const DIMENSIONS_WIDTH: f32 = 96.0;
const WAIT_LIMIT: Duration = Duration::from_secs(3600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Mosaic,
    Components,
    Motions,
    Image,
    WindowFrame,
}

const VIEWS: [(View, &str); 5] = [
    (View::Mosaic, "Mosaico"),
    (View::Components, "Peças"),
    (View::Motions, "Movimentos"),
    (View::Image, "Imagem"),
    (View::WindowFrame, "Moldura"),
];

pub(crate) struct Gallery {
    view: View,
    folder: PathBuf,
    search_box: Entity<SearchBox>,
    search_task: Option<Task<()>>,
    mosaic: Entity<Mosaic>,
    components: Option<Entity<Components>>,
    motions: Option<Entity<Motions>>,
    image_page: Option<Entity<ImagePage>>,
    example: Option<Entity<Example>>,
    favorites: HashSet<usize>,
    status: SharedString,
    nothing_found: bool,
}

pub(crate) fn open(invocation: Invocation, opened_at: Instant) {
    gpui_platform::application().run(move |cx: &mut App| {
        let mode = if invocation.dark {
            ColorMode::Dark
        } else {
            ColorMode::Light
        };
        if let Err(error) = init(cx, Brand::NEUTRAL, mode) {
            eprintln!("{error}");
            return cx.quit();
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let area = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(area)),
            titlebar: Some(TitlebarOptions {
                title: Some("galeria".into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let opening = cx.open_window(options, move |window, cx| {
            let gallery = cx.new(|cx| Gallery::new(invocation, opened_at, window, cx));
            cx.new(|cx| Stage::new(gallery, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = opening.await {
                eprintln!("{error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

impl Gallery {
    fn new(
        invocation: Invocation,
        opened_at: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let gallery = cx.weak_entity();
        let mosaic = cx.new(|cx| {
            let mut mosaic = Mosaic::new(Arc::new(NoItems), cx)
                .with_actions(move |index, cx| vec![star(&gallery, index, cx)]);
            mosaic.show_columns([ListColumn::new("Medidas", DIMENSIONS_WIDTH).number()], cx);
            mosaic
        });
        cx.observe(&mosaic, |_, _, cx| cx.notify()).detach();
        if invocation.measure {
            measurement::init(mosaic.clone(), opened_at, window, cx);
        }
        let search_box = cx.new(|cx| SearchBox::new("gato tipo:imagem estrelas:5", cx));
        cx.subscribe_in(
            &search_box,
            window,
            |gallery, _, _: &Searched, window, cx| {
                gallery.search(window, cx);
            },
        )
        .detach();
        follow(invocation.folder.clone(), window, cx);
        let mut gallery = Self {
            view: View::Mosaic,
            folder: invocation.folder,
            search_box,
            search_task: None,
            mosaic,
            components: None,
            motions: None,
            image_page: None,
            example: None,
            favorites: HashSet::new(),
            status: "Abrindo".into(),
            nothing_found: false,
        };
        gallery.show(invocation.view, window, cx);
        gallery.search(window, cx);
        gallery
    }

    pub fn toggle_view(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.mosaic.update(cx, |mosaic, cx| {
            let other = match mosaic.view() {
                rookery_ui::ViewMode::Mosaic => rookery_ui::ViewMode::List,
                rookery_ui::ViewMode::Grid | rookery_ui::ViewMode::List => {
                    rookery_ui::ViewMode::Mosaic
                }
            };
            mosaic.set_view(other, cx);
        });
    }

    pub fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        let typed = self.search_box.read(cx).text(cx).to_owned();
        let search_task = cx
            .background_executor()
            .spawn(async move { Shelf::search(&folder, &typed) });
        self.search_task = Some(cx.spawn_in(window, async move |gallery, cx| {
            let shelf = search_task.await;
            let _window_closed = gallery.update_in(cx, |gallery, window, cx| {
                gallery.receive(shelf, window, cx);
            });
        }));
    }

    fn show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        match view {
            View::Mosaic => {}
            View::Components => {
                self.components
                    .get_or_insert_with(|| cx.new(|cx| Components::new(Subject::ALL, window, cx)));
            }
            View::Motions => {
                self.motions.get_or_insert_with(|| Motions::new(window, cx));
            }
            View::Image => {
                self.image_page
                    .get_or_insert_with(|| cx.new(ImagePage::new));
            }
            View::WindowFrame => {
                self.example.get_or_insert_with(|| cx.new(Example::new));
            }
        }
        cx.notify();
    }

    fn content(&self) -> AnyElement {
        let selected = match self.view {
            View::Mosaic => None,
            View::Components => self.components.clone().map(IntoElement::into_any_element),
            View::Motions => self.motions.clone().map(IntoElement::into_any_element),
            View::Image => self.image_page.clone().map(IntoElement::into_any_element),
            View::WindowFrame => self.example.clone().map(IntoElement::into_any_element),
        };
        selected.unwrap_or_else(|| self.items())
    }

    fn items(&self) -> AnyElement {
        let empty_state = self.nothing_found.then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .child(EmptyState::new(
                    Icon::Search,
                    "Nada encontrado",
                    "Tente uma palavra mais curta ou apague um filtro.",
                ))
        });
        div()
            .relative()
            .size_full()
            .child(self.mosaic.clone())
            .children(empty_state)
            .into_any_element()
    }

    fn tabs(&self, cx: &mut Context<Self>) -> Tabs {
        let selected = VIEWS
            .iter()
            .position(|(view, _)| *view == self.view)
            .unwrap_or_default();
        VIEWS
            .iter()
            .fold(
                Tabs::new("vistas", "Vistas da galeria", selected),
                |tabs, (_, name)| tabs.tab(*name),
            )
            .on_choose(cx.processor(|gallery, index: usize, window, cx| {
                gallery.show(VIEWS[index].0, window, cx);
            }))
    }

    fn mosaic_tools(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.view != View::Mosaic {
            return Vec::new();
        }
        let (view, column_width) = {
            let mosaic = self.mosaic.read(cx);
            (mosaic.view(), mosaic.column_width())
        };
        let mosaic = self.mosaic.clone();
        let size_slider = Slider::new(
            "tamanho",
            "Tamanho das miniaturas",
            column_width,
            120.0..=320.0,
        )
        .step(10.0)
        .describe(|points| format!("{points:.0} pontos"))
        .on_change(move |new, _, cx| {
            mosaic.update(cx, |mosaic, cx| mosaic.set_column_width(new, cx));
        });
        let mosaic = self.mosaic.clone();
        let views = [
            rookery_ui::ViewMode::Mosaic,
            rookery_ui::ViewMode::Grid,
            rookery_ui::ViewMode::List,
        ];
        let selected = views.iter().position(|other| *other == view);
        let switcher = SegmentedControl::new("vista", "Vista", selected.unwrap_or_default())
            .option_with_icon(Icon::Mosaic, "Mosaico")
            .option_with_icon(Icon::Grid, "Grade")
            .option_with_icon(Icon::List, "Lista")
            .on_choose(move |new, _, cx| {
                mosaic.update(cx, |mosaic, cx| mosaic.set_view(views[new], cx));
            });
        vec![
            div()
                .w(px(SLIDER_WIDTH))
                .child(size_slider)
                .into_any_element(),
            switcher.into_any_element(),
        ]
    }

    fn receive(
        &mut self,
        shelf: Result<Shelf, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match shelf {
            Ok(shelf) => {
                self.favorites.clear();
                self.status = pluralize(shelf.total(), "item", "itens").into();
                self.nothing_found = shelf.total() == 0;
                self.mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_source(Arc::new(shelf), window, cx);
                });
            }
            Err(error) => self.status = error.to_string().into(),
        }
        cx.notify();
    }
}

fn star(gallery: &WeakEntity<Gallery>, index: usize, cx: &App) -> IconButton {
    let favorite = gallery
        .upgrade()
        .is_some_and(|gallery| gallery.read(cx).favorites.contains(&index));
    let state = if favorite {
        State::Active
    } else {
        State::Normal
    };
    let gallery = gallery.clone();
    IconButton::new("favorito", Icon::Star, "Favorito")
        .state(state)
        .sparkle()
        .on_click(move |_, _, cx| {
            let _window_closed = gallery.update(cx, |gallery, cx| {
                if !gallery.favorites.remove(&index) {
                    gallery.favorites.insert(index);
                }
                cx.notify();
            });
        })
}

fn follow(folder: PathBuf, window: &mut Window, cx: &mut Context<Gallery>) {
    let opening = cx
        .background_executor()
        .spawn(async move { Reader::open(folder)?.watcher() });
    cx.spawn_in(window, async move |gallery, cx| {
        let mut watcher = opening.await;
        while let Ok(mut awake) = watcher {
            let wait = cx
                .background_executor()
                .spawn(async move { (awake.wait(WAIT_LIMIT), awake) });
            let (changed, returned) = wait.await;
            watcher = changed.and(Ok(returned));
            let window_open = gallery.update_in(cx, Gallery::search);
            if window_open.is_err() {
                return;
            }
        }
    })
    .detach();
}

struct NoItems;

impl TileSource for NoItems {
    fn total(&self) -> usize {
        0
    }

    fn tile(&self, _index: usize) -> rookery_ui::Tile {
        rookery_ui::Tile {
            width: 1.0,
            height: 1.0,
            color: rookery_tokens::neutral::N100,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (label, next) = match theme.mode {
            ColorMode::Light => ("Escuro", ColorMode::Dark),
            ColorMode::Dark => ("Claro", ColorMode::Light),
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(px(space::S12))
                    .py(px(space::S8))
                    .gap(px(space::S12))
                    .child(Label::new(self.status.clone(), text::BODY_MEDIUM))
                    .child(div().w(px(SEARCH_BOX_WIDTH)).child(self.search_box.clone()))
                    .children(self.mosaic_tools(cx))
                    .child(self.tabs(cx))
                    .child(
                        Button::new("modo", label)
                            .on_click(move |_, _, cx| set_color_mode(cx, next)),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.content()))
    }
}
