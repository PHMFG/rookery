use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    AnyElement, AnyView, App, Bounds, ContentMask, Context, DragMoveEvent, Element, ElementId,
    Entity, ExternalPaths, Global, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, ParentElement, Pixels, PlatformInput, Point, Render, Style, Styled,
    WeakEntity, Window, WindowId, canvas, div, point, px, relative,
};
use rookery_tokens::{Color, Theme, curve, duration, front};

use crate::appearance::{Nightfall, StagePart, final_theme, in_scene, nightfall, nightfall_side};
use crate::motion::clock::{now, on_beat, still};
use crate::motion::flight::Flight;
use crate::motion::front::Side;
use crate::scale::UiScale;
use crate::text_size;

#[derive(Default)]
struct Backstage {
    stages: RefCell<HashMap<WindowId, WeakEntity<Stage>>>,
    places: RefCell<HashMap<(WindowId, ElementId), Bounds<Pixels>>>,
    landings: RefCell<HashMap<(WindowId, ElementId), Instant>>,
    glyphs: RefCell<HashMap<WindowId, Point<Pixels>>>,
}

impl Global for Backstage {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Landing {
    Nothing,
    StillInFlight,
    Lit,
}

pub(crate) fn register(cx: &mut App) {
    cx.set_global(Backstage::default());
}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

pub(crate) fn mark_glyph(middle: Point<Pixels>, window: &Window, cx: &App) {
    cx.global::<Backstage>()
        .glyphs
        .borrow_mut()
        .insert(window_id(window), middle);
}

pub(crate) fn glyph_position(window: &Window, cx: &App) -> Option<Point<Pixels>> {
    cx.global::<Backstage>()
        .glyphs
        .borrow()
        .get(&window_id(window))
        .copied()
}

pub(crate) fn mark_place(id: ElementId) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            cx.global::<Backstage>()
                .places
                .borrow_mut()
                .insert((window_id(window), id), area);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset(px(0.0))
}

pub(crate) fn landing_of(id: &ElementId, window: &mut Window, cx: &App) -> Landing {
    let now = now(cx);
    let landing = landing_now(id, now, window, cx);
    if landing != Landing::Nothing {
        on_beat(Some(now + duration::BEAT), window, cx);
    }
    landing
}

fn landing_now(id: &ElementId, now: Instant, window: &Window, cx: &App) -> Landing {
    let key = (window_id(window), id.clone());
    let mut landings = cx.global::<Backstage>().landings.borrow_mut();
    match landings.get(&key) {
        None => Landing::Nothing,
        Some(when) if now < *when => Landing::StillInFlight,
        Some(when) if now < *when + duration::NOTICE => Landing::Lit,
        Some(_) => {
            landings.remove(&key);
            Landing::Nothing
        }
    }
}

pub(crate) fn light_up(id: ElementId, when: Instant, window: &mut Window, cx: &App) {
    cx.global::<Backstage>()
        .landings
        .borrow_mut()
        .insert((window_id(window), id), when);
    window.refresh();
}

pub fn fly_to(
    departure: Bounds<Pixels>,
    folder: impl Into<ElementId>,
    colors: [Color; 3],
    window: &mut Window,
    cx: &mut App,
) {
    let folder = folder.into();
    let now = now(cx);
    let key = (window_id(window), folder.clone());
    let backstage = cx.global::<Backstage>();
    let place = backstage.places.borrow().get(&key).copied();
    let stage = backstage
        .stages
        .borrow()
        .get(&key.0)
        .and_then(WeakEntity::upgrade);
    let (Some(stage), Some(place), false) = (stage, place, still(cx)) else {
        return light_up(folder, now, window, cx);
    };
    let middle = place.size.height / 2.0;
    let flight = Flight::new(departure, place.origin + point(middle, middle), colors, now);
    stage.update(cx, |stage, cx| {
        stage.flights.push(flight);
        cx.notify();
    });
    light_up(folder, now + duration::CROSSING, window, cx);
}

pub struct Stage {
    content: AnyView,
    flights: Vec<Flight>,
}

impl Stage {
    pub fn new(content: impl Into<AnyView>, window: &Window, cx: &mut Context<Self>) -> Self {
        let stage = cx.weak_entity();
        cx.global::<Backstage>()
            .stages
            .borrow_mut()
            .insert(window_id(window), stage);
        Self {
            content: content.into(),
            flights: Vec::new(),
        }
    }
}

fn let_files_reach_the_pointer(
    drag: &DragMoveEvent<ExternalPaths>,
    window: &mut Window,
    cx: &mut App,
) {
    if window.last_input_was_keyboard() {
        let movement = drag.event.clone();
        window.defer(cx, move |window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(movement), cx);
        });
    }
}

fn paint_flights(stage: &Entity<Stage>, window: &mut Window, cx: &mut App) {
    let now = now(cx);
    let next_tick = stage.update(cx, |stage, _| {
        stage.flights.retain(|flight| !flight.finished(now));
        for flight in &stage.flights {
            flight.paint(now, window);
        }
        stage
            .flights
            .iter()
            .filter_map(|flight| flight.next_tick(now))
            .min()
    });
    on_beat(next_tick, window, cx);
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        text_size::apply(window, cx);
        let stage = cx.entity();
        let flights = (!self.flights.is_empty()).then(|| {
            let sky = canvas(
                |_, _, _| (),
                move |_, (), window, cx| paint_flights(&stage, window, cx),
            );
            gpui::deferred(sky.absolute().inset(px(0.0)))
                .with_priority(crate::layer::Layer::Notice as usize)
        });
        div()
            .relative()
            .size_full()
            .on_drag_move(let_files_reach_the_pointer)
            .child(Scene {
                content: self.content.clone(),
                live: None,
                ghost: None,
                nightfall: None,
            })
            .children(flights)
    }
}

struct Scene {
    content: AnyView,
    live: Option<AnyElement>,
    ghost: Option<AnyElement>,
    nightfall: Option<Nightfall>,
}

impl Scene {
    fn by_parts<R>(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        mut act: impl FnMut(&mut AnyElement, &mut Window, &mut App) -> R,
    ) -> Vec<R> {
        let mut done = Vec::new();
        if let (Some(nightfall), Some(ghost)) = (self.nightfall, &mut self.ghost) {
            done.push(in_scene(nightfall.before, StagePart::Ghost, cx, |cx| {
                act(ghost, window, cx)
            }));
        }
        if let Some(live) = &mut self.live {
            let theme: Theme = final_theme(cx);
            done.push(if self.nightfall.is_some() {
                in_scene(theme, StagePart::Live, cx, |cx| act(live, window, cx))
            } else {
                act(live, window, cx)
            });
        }
        done
    }

    fn split_areas(
        &self,
        area: Bounds<Pixels>,
        scale: UiScale,
        now: Instant,
    ) -> Option<[Bounds<Pixels>; 2]> {
        let nightfall = self.nightfall?;
        let rows = scale.cells(area.size.height);
        let progress = nightfall.timeline.progress(curve::S, now);
        let passed_cells = progress * (rows + front::WINDOW) - front::WINDOW / 2.0;
        let passed_cells = (scale.cell() * passed_cells.round())
            .max(px(0.0))
            .min(area.size.height);
        let cut = |y: Pixels| {
            [
                Bounds::from_corners(area.origin, point(area.right(), y)),
                Bounds::from_corners(point(area.left(), y), area.bottom_right()),
            ]
        };
        Some(match nightfall_side(&nightfall) {
            Side::Down => cut(area.bottom() - passed_cells),
            _ => {
                let [top, bottom] = cut(area.top() + passed_cells);
                [bottom, top]
            }
        })
    }
}

fn full_screen(content: &AnyView) -> gpui::Div {
    div().absolute().inset_0().child(content.clone())
}

impl Element for Scene {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.nightfall = nightfall(cx).filter(|_| !window.is_a11y_active());
        self.ghost = self
            .nightfall
            .map(|_| full_screen(&self.content).id("ghost").into_any_element());
        let live = full_screen(&self.content);
        self.live = Some(if self.nightfall.is_some() {
            live.occlude().into_any_element()
        } else {
            live.into_any_element()
        });
        let children = self.by_parts(window, cx, |part, window, cx| {
            part.request_layout(window, cx)
        });
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, children, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _request: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.by_parts(window, cx, |part, window, cx| {
            part.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _request: &mut (),
        _preload: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let now = now(cx);
        let mut masks = self
            .split_areas(area, UiScale::of(window), now)
            .into_iter()
            .flatten()
            .map(|bounds| ContentMask { bounds });
        self.by_parts(window, cx, |part, window, cx| {
            window.with_content_mask(masks.next(), |window| part.paint(window, cx));
        });
        let next_tick = self.nightfall.and_then(|nightfall| {
            let after = now + duration::BEAT;
            nightfall.timeline.next_tick(now).or(Some(after))
        });
        on_beat(next_tick, window, cx);
    }
}
