use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    div,
};
use image::{Rgb, RgbImage};
use rookery_tokens::{Color, space, text};
use rookery_ui::{
    Attached, Button, ImagePoint, ImageViewer, Label, NumberedMark, Photo, State, ThemeExt,
    ViewerEvent, scaled,
};

const SKY: Color = Color::hex(0xE8C9A8);
const HILL: Color = Color::hex(0x8A5A3A);
const SUN: Color = Color::hex(0x6A4A7A);
const PICTURE_SIZE: (u32, u32) = (3000, 2000);
const ZOOM_WIDTH: f32 = 96.0;
const INITIAL_POINTS: [ImagePoint; 2] = [
    ImagePoint { x: 0.6, y: 0.478 },
    ImagePoint { x: 0.33, y: 0.389 },
];

struct Marks {
    points: Vec<ImagePoint>,
    open: Option<usize>,
}

impl Marks {
    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        self.open = (self.open != Some(index)).then_some(index);
        cx.notify();
    }
}

fn attach(marks: &Entity<Marks>, cx: &App) -> Vec<Attached> {
    let Marks { points, open } = marks.read(cx);
    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let marks = marks.clone();
            let mark = NumberedMark::new(("annotation", index), index + 1, "Annotation")
                .state(State::from(*open == Some(index)))
                .on_click(move |_, _, cx| marks.update(cx, |marks, cx| marks.toggle(index, cx)));
            Attached::new(*point, mark)
        })
        .collect()
}

pub(crate) struct ImagePage {
    pub viewer: Entity<ImageViewer>,
    annotating: bool,
}

impl ImagePage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let marks = cx.new(|_| Marks {
            points: INITIAL_POINTS.to_vec(),
            open: None,
        });
        let attached = marks.clone();
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx).attach(move |cx| attach(&attached, cx));
            let ratio = PICTURE_SIZE.1 as f32 / PICTURE_SIZE.0 as f32;
            let photo = Photo::new("jabiru-on-the-nest.png", HILL, Bounds::default(), ratio);
            let (width, height) = PICTURE_SIZE;
            viewer.show(photo, move || Some(landscape(width, height).into()), cx);
            viewer
        });
        cx.observe(&viewer, |_, _, cx| cx.notify()).detach();
        cx.observe(&marks, |image, _, cx| {
            image.viewer.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.subscribe(&viewer, move |image, _, event, cx| {
            if let ViewerEvent::Clicked(point) = event
                && std::mem::take(&mut image.annotating)
            {
                marks.update(cx, |marks, cx| {
                    marks.points.push(*point);
                    cx.notify();
                });
                cx.notify();
            }
        })
        .detach();
        Self {
            viewer,
            annotating: false,
        }
    }
}

fn landscape(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let color = color_at(x as f32 / width as f32, y as f32 / height as f32);
        let [red, green, blue, _] = color.rgba().to_be_bytes();
        Rgb([red, green, blue])
    })
}

fn color_at(x: f32, y: f32) -> Color {
    let slope = 0.75 - 0.45 * (1.0 - (x - 0.42).abs() * 2.2).max(0.0);
    if y > slope {
        HILL
    } else if (x - 0.68).hypot(y - 0.24) < 0.1 {
        SUN
    } else {
        SKY
    }
}

impl Render for ImagePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = if self.annotating {
            "Click where the annotation goes."
        } else {
            "Pinch, double-click, ⌘0, and ⌘9 change the zoom."
        };
        let annotate =
            Button::new("annotate", "Annotate").on_click(cx.listener(|image, _, _, cx| {
                image.annotating = true;
                cx.notify();
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(scaled(space::S8))
            .p(scaled(space::S12))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(scaled(space::S12))
                    .child(Label::new(message, text::LABEL_SMALL).color(cx.theme().text.weak))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(scaled(space::S12))
                            .child(annotate)
                            .child(
                                div()
                                    .w(scaled(ZOOM_WIDTH))
                                    .child(ImageViewer::zoom_slider(&self.viewer, cx)),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.viewer.clone()))
    }
}
