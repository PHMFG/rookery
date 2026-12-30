use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Bounds, ContentMask, Context, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ObjectFit, ParentElement, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, canvas, div, size,
};
use rookery_macos::{ModelFrame, ModelRenderer};
use rookery_preview::{Angle, Model, ModelStand};
use rookery_tokens::{Color, Theme, radius};
use rookery_ui::{Icon, ThemeExt};

use crate::failed::failed as cannot_open;
use crate::focus::ring;

const NOT_OPENED: &str = "The file is damaged, or it has nothing that can be shown.";
const SHORTCUTS: &str = "Shift+Left Shift+Right Shift+Up Shift+Down 0";
const RADIANS_PER_POINT: f32 = 0.01;
const RADIANS_PER_KEY: f32 = std::f32::consts::PI / 12.0;
const STEEPEST: f32 = 1.5;
const SIZE_AT_REST: Duration = Duration::from_millis(150);

type Shade = fn(&Theme) -> Color;
type Placeholder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelSource {
    Model(PathBuf),
    Texture(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TurnedBy {
    #[default]
    Dragging,
    Moving,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelEvent {
    Ready,
    Failed(SharedString),
}

enum Stage {
    Waiting,
    Opening { _reading: Task<()> },
    Ready(Box<Live>),
    Failed,
}

struct Loaded {
    renderer: ModelRenderer,
    stand: ModelStand,
    size: (u32, u32),
}

struct Live {
    renderer: ModelRenderer,
    stand: ModelStand,
    frame: Option<ModelFrame>,
    size: (u32, u32),
    asked: (u32, u32),
    asked_at: Instant,
}

struct Wanted(Arc<AtomicBool>);

impl Drop for Wanted {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

pub struct ModelViewer {
    source: ModelSource,
    stage: Stage,
    wanted: Wanted,
    name: SharedString,
    angle: Angle,
    turned_by: TurnedBy,
    hand: Option<Point<Pixels>>,
    placeholder: Option<Placeholder>,
    background: Shade,
    focus: FocusHandle,
}

impl EventEmitter<ModelEvent> for ModelViewer {}

impl Focusable for ModelViewer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ModelViewer {
    pub fn prepare(cx: &App) {
        cx.background_spawn(async {
            let _told_by_the_first_model = ModelRenderer::prepare();
        })
        .detach();
    }

    pub fn new(name: impl Into<SharedString>, source: ModelSource, cx: &mut Context<Self>) -> Self {
        Self {
            source,
            stage: Stage::Waiting,
            wanted: Wanted(Arc::new(AtomicBool::new(true))),
            name: name.into(),
            angle: Angle::START,
            turned_by: TurnedBy::default(),
            hand: None,
            placeholder: None,
            background: |theme| theme.background.panel,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn turned_by(mut self, turned_by: TurnedBy) -> Self {
        self.turned_by = turned_by;
        self
    }

    pub fn placeholder<E: IntoElement>(
        mut self,
        placeholder: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.placeholder = Some(Rc::new(move |window, cx| {
            placeholder(window, cx).into_any_element()
        }));
        self
    }

    pub fn with_background(mut self, background: fn(&Theme) -> Color) -> Self {
        self.background = background;
        self
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.stage, Stage::Ready(_))
    }

    pub const fn angle(&self) -> Angle {
        self.angle
    }

    pub fn turn(&mut self, to_the_right: f32, down: f32, cx: &mut Context<Self>) {
        if !to_the_right.is_finite() || !down.is_finite() {
            return;
        }
        self.angle = Angle {
            yaw: (self.angle.yaw + to_the_right) % std::f32::consts::TAU,
            pitch: (self.angle.pitch + down).clamp(-STEEPEST, STEEPEST),
        };
        cx.notify();
    }

    pub fn turn_back(&mut self, cx: &mut Context<Self>) {
        self.angle = Angle::START;
        cx.notify();
    }

    fn open(&mut self, size: (u32, u32), background: [u8; 3], cx: &mut Context<Self>) {
        if !matches!(self.stage, Stage::Waiting) {
            return;
        }
        let (source, angle) = (self.source.clone(), self.angle);
        let wanted = Arc::clone(&self.wanted.0);
        let reading = cx.background_spawn(async move {
            load(&source, angle, size, background, &|| {
                wanted.load(Ordering::Relaxed)
            })
        });
        self.stage = Stage::Opening {
            _reading: cx.spawn(async move |viewer, cx| {
                let loaded = reading.await;
                let _viewer_dropped = viewer.update(cx, |viewer, cx| viewer.receive(loaded, cx));
            }),
        };
    }

    fn receive(&mut self, loaded: Result<Loaded, SharedString>, cx: &mut Context<Self>) {
        let (stage, event) = match loaded {
            Ok(loaded) => (Stage::Ready(Box::new(Live::new(loaded))), ModelEvent::Ready),
            Err(cause) => (Stage::Failed, ModelEvent::Failed(cause)),
        };
        self.stage = stage;
        cx.emit(event);
        cx.notify();
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.click_count == 2 {
            self.turn_back(cx);
        }
        self.hand = Some(event.position);
        self.focus.focus(window, cx);
    }

    fn follow(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let turning = match self.turned_by {
            TurnedBy::Dragging => {
                self.hand.is_some() && event.pressed_button == Some(MouseButton::Left)
            }
            TurnedBy::Moving => event.pressed_button.is_none(),
        };
        let before = self.hand.take();
        if !turning {
            return;
        }
        self.hand = Some(event.position);
        let Some(before) = before else {
            return;
        };
        let step = event.position - before;
        self.turn(
            f32::from(step.x) * RADIANS_PER_POINT,
            f32::from(step.y) * RADIANS_PER_POINT,
            cx,
        );
    }

    fn press_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let others = keys.modifiers.platform || keys.modifiers.control || keys.modifiers.alt;
        match (keys.key.as_str(), keys.modifiers.shift) {
            _ if others => return,
            ("left", true) => self.turn(-RADIANS_PER_KEY, 0.0, cx),
            ("right", true) => self.turn(RADIANS_PER_KEY, 0.0, cx),
            ("up", true) => self.turn(0.0, -RADIANS_PER_KEY, cx),
            ("down", true) => self.turn(0.0, RADIANS_PER_KEY, cx),
            ("0", false) => self.turn_back(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn next_frame(&mut self, asked: (u32, u32), background: [u8; 3]) -> Option<(ModelFrame, bool)> {
        let Stage::Ready(live) = &mut self.stage else {
            return None;
        };
        live.next_frame(self.angle, asked, background)
    }

    fn state(&self) -> SharedString {
        let from_start = |now: f32, start: f32| (now - start).to_degrees().round();
        match &self.stage {
            Stage::Waiting | Stage::Opening { .. } => "opening".into(),
            Stage::Failed => "can't open".into(),
            Stage::Ready(_) => {
                let across = from_start(self.angle.yaw, Angle::START.yaw);
                let down = from_start(self.angle.pitch, Angle::START.pitch);
                format!("turned {across} degrees across and {down} down").into()
            }
        }
    }
}

impl Live {
    fn new(loaded: Loaded) -> Self {
        Self {
            renderer: loaded.renderer,
            stand: loaded.stand,
            frame: None,
            size: loaded.size,
            asked: loaded.size,
            asked_at: Instant::now(),
        }
    }

    fn next_frame(
        &mut self,
        angle: Angle,
        asked: (u32, u32),
        background: [u8; 3],
    ) -> Option<(ModelFrame, bool)> {
        if self.asked != asked {
            (self.asked, self.asked_at) = (asked, Instant::now());
        }
        let resizing = self.asked != self.size;
        if resizing && self.asked_at.elapsed() >= SIZE_AT_REST {
            let _keeps_the_size_it_had = self.renderer.resize(asked);
            self.size = asked;
        }
        let camera = self.stand.camera(angle, self.size);
        if let Some(frame) = self.renderer.frame(camera, background) {
            self.frame = Some(frame);
        }
        let moving = resizing || self.renderer.is_drawing();
        self.frame.clone().map(|frame| (frame, moving))
    }
}

fn load(
    source: &ModelSource,
    angle: Angle,
    size: (u32, u32),
    background: [u8; 3],
    wanted: &dyn Fn() -> bool,
) -> Result<Loaded, SharedString> {
    let model = match source {
        ModelSource::Model(path) => Model::open(path, wanted),
        ModelSource::Texture(path) => Model::from_texture(path, wanted),
    }
    .map_err(|failure| failure.to_string())?;
    let stand = model.stand().map_err(|failure| failure.to_string())?;
    let in_macos = |failure: rookery_macos::Failure| failure.to_string();
    let mut renderer = ModelRenderer::new(&model.mesh(), size, wanted).map_err(in_macos)?;
    renderer
        .finished_frame(stand.camera(angle, size), background)
        .map_err(in_macos)?;
    Ok(Loaded {
        renderer,
        stand,
        size,
    })
}

impl Render for ModelViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let failed = matches!(self.stage, Stage::Failed);
        let placeholder = self
            .placeholder
            .clone()
            .filter(|_| !self.is_ready())
            .map(|placeholder| placeholder(window, cx));
        let explains = failed && placeholder.is_none();
        let alone = self.turned_by == TurnedBy::Dragging;
        div()
            .id("model")
            .relative()
            .size_full()
            .when(alone, |element| {
                element
                    .role(Role::Image)
                    .aria_label(self.name.clone())
                    .aria_value(self.state())
                    .aria_keyshortcuts(SHORTCUTS)
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(Self::press_key))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            })
            .children(placeholder.map(|shown| div().absolute().inset_0().child(shown)))
            .children(explains.then(|| {
                let title = self.source.failed_title();
                cannot_open(Icon::Model3d, title, NOT_OPENED)
            }))
            .child(screen(cx.entity(), self.background))
            .children(
                alone
                    .then(|| ring(&self.focus, radius::CONTROL, window, cx))
                    .flatten(),
            )
    }
}

fn screen(viewer: Entity<ModelViewer>, background: Shade) -> impl IntoElement {
    let follower = viewer.clone();
    canvas(
        move |area, window, cx| {
            let [red, green, blue, _] = background(&cx.theme()).rgba().to_be_bytes();
            let (asked, background) = (in_pixels(area, window), [red, green, blue]);
            let shown = viewer.update(cx, |viewer, cx| {
                viewer.open(asked, background, cx);
                viewer.next_frame(asked, background)
            });
            let (frame, moving) = shown?;
            if moving {
                window.request_animation_frame();
            }
            Some(frame)
        },
        move |area, frame, window, _| {
            let hovering = follower.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                hovering.update(cx, |viewer, cx| {
                    let over = area.contains(&event.position);
                    let held = viewer.turned_by == TurnedBy::Dragging && viewer.hand.is_some();
                    if phase.bubble() && (over || held) {
                        viewer.follow(event, cx);
                    } else if phase.bubble() {
                        viewer.hand = None;
                    }
                });
            });
            if let Some(frame) = frame {
                window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                    let (width, height) = frame.dimensions();
                    let shape = size(width.into(), height.into());
                    let place = ObjectFit::Contain.get_bounds(area, shape);
                    window.paint_surface(place, frame.into());
                });
            }
        },
    )
    .absolute()
    .inset_0()
}

fn in_pixels(area: Bounds<Pixels>, window: &Window) -> (u32, u32) {
    let side = |points: Pixels| (f32::from(points) * window.scale_factor()).round().max(1.0) as u32;
    (side(area.size.width), side(area.size.height))
}

impl ModelSource {
    pub fn path(&self) -> &Path {
        match self {
            Self::Model(path) | Self::Texture(path) => path,
        }
    }

    const fn failed_title(&self) -> &'static str {
        match self {
            Self::Model(_) => "This model can't open",
            Self::Texture(_) => "This texture can't open",
        }
    }
}
