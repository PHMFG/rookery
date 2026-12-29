use gpui::{
    AppContext, Bounds, Context, Entity, InteractiveElement, Modifiers, MouseButton, ParentElement,
    Pixels, Styled, TestAppContext, VisualTestContext, div, point, px, size,
};
use image::DynamicImage;
use rookery_tokens::neutral;
use rookery_ui::{Attached, ImagePoint, ImageViewer, NumberedMark, Photo, State, ViewerEvent};

use crate::support::{EventLog, build, click_at, draw, place, press_key, tree};

const NUMBERS: [(&str, usize); 3] = [("one", 1), ("two", 28), ("three", 128)];
const POINTS: [ImagePoint; 3] = [
    ImagePoint { x: 0.6, y: 0.5 },
    ImagePoint { x: 0.3, y: 0.4 },
    ImagePoint { x: 0.45, y: 0.6 },
];

fn with_marks(cx: &mut TestAppContext) -> (EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div()
            .flex()
            .items_start()
            .children(NUMBERS.map(|(name, number)| {
                let mark = NumberedMark::new(name, number, format!("Note {name}"))
                    .state(State::from(name == "two"))
                    .on_click(events.on_click(name));
                div().debug_selector(|| name.into()).child(mark)
            }))
    });
    (log, cx)
}

#[gpui::test]
fn one_and_two_digits_keep_the_square_and_three_only_widen_it(cx: &mut TestAppContext) {
    let (_, cx) = with_marks(cx);
    let [one, two, three] = ["one", "two", "three"].map(|name| place(cx, name).size);
    assert_eq!(one, size(px(28.0), px(28.0)));
    assert_eq!(two, one);
    assert_eq!(three.height, one.height);
}

#[gpui::test]
fn the_reader_says_the_number_the_name_and_whether_it_is_open(cx: &mut TestAppContext) {
    let (_, cx) = with_marks(cx);
    let tree = tree(cx);
    for (name, open) in [
        ("1, Note one", false),
        ("28, Note two", true),
        ("128, Note three", false),
    ] {
        assert_eq!(tree.node("Button", name).expanded(), Some(open), "{name}");
    }
}

#[gpui::test]
fn enter_and_space_do_the_same_as_a_click(cx: &mut TestAppContext) {
    let (log, cx) = with_marks(cx);
    press_key(cx, "tab enter tab space");
    let corner = place(cx, "three").origin + point(px(1.0), px(1.0));
    click_at(cx, corner, 1);
    assert_eq!(log.events(), ["one", "two", "three"]);
}

struct Annotated<'a> {
    viewer: Entity<ImageViewer>,
    log: EventLog,
    cx: &'a mut VisualTestContext,
}

impl Annotated<'_> {
    fn change(&mut self, change: impl FnOnce(&mut ImageViewer, &mut Context<ImageViewer>)) {
        self.cx.update(|_, cx| self.viewer.update(cx, change));
        self.cx.run_until_parked();
    }

    fn corner(&mut self) -> gpui::Point<Pixels> {
        let corner = ImagePoint { x: 0.0, y: 0.0 };
        self.cx
            .update(|_, cx| self.viewer.read(cx).on_screen(corner))
            .expect("the viewer has already been drawn")
    }
}

fn on_an_image(cx: &mut TestAppContext) -> Annotated<'_> {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let clicks = events.clone();
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx).attach(move |_| {
                let marks = POINTS.into_iter().zip(NUMBERS).enumerate();
                marks
                    .map(|(index, (point, (name, _)))| {
                        let mark = NumberedMark::new(name, index + 1, name)
                            .on_click(clicks.on_click(name));
                        let mark = div().debug_selector(|| name.into()).child(mark);
                        Attached::new(point, mark)
                    })
                    .collect()
            });
            let photo = Photo::new("toucan", neutral::N300, Bounds::default(), 2.0 / 3.0);
            viewer.show(photo, || Some(DynamicImage::new_rgb8(3000, 2000)), cx);
            viewer
        });
        cx.subscribe(&viewer, move |_, event, _| match event {
            ViewerEvent::Clicked(_) => events.annotate("clicked the image"),
            ViewerEvent::FailedToOpen => events.annotate("did not open"),
        })
        .detach();
        kept = Some(viewer.clone());
        Box::new(move |_, _| div().w(px(600.0)).h(px(400.0)).child(viewer.clone()))
    });
    cx.run_until_parked();
    Annotated {
        viewer: kept.expect("the viewer was built"),
        log,
        cx,
    }
}

#[gpui::test]
fn on_an_image_the_mark_stays_centered_at_any_zoom(cx: &mut TestAppContext) {
    let mut probe = on_an_image(cx);
    for zoom in [0.2, 0.35, 0.5] {
        probe.change(|viewer, cx| viewer.set_zoom(zoom, cx));
        let viewer = &probe.viewer;
        let spot = probe
            .cx
            .update(|_, cx| viewer.read(cx).on_screen(POINTS[2]))
            .expect("the viewer has already been drawn");
        let off = place(probe.cx, "three").center() - spot;
        assert!(off.x.abs() <= px(1.0) && off.y.abs() <= px(1.0), "{zoom}");
    }
}

#[gpui::test]
fn pressing_the_edge_of_a_mark_neither_moves_nor_clicks_the_image(cx: &mut TestAppContext) {
    let mut probe = on_an_image(cx);
    probe.change(|viewer, cx| viewer.set_zoom(0.5, cx));
    let before = probe.corner();
    let edge = place(probe.cx, "three").origin + point(px(1.0), px(1.0));
    click_at(probe.cx, edge, 1);
    assert_eq!(probe.log.events(), ["three"]);
    let away = edge + point(px(60.0), px(0.0));
    let none = Modifiers::default();
    probe.cx.simulate_mouse_down(edge, MouseButton::Left, none);
    probe.cx.simulate_mouse_move(away, MouseButton::Left, none);
    probe.cx.simulate_mouse_up(away, MouseButton::Left, none);
    assert_eq!(probe.log.events(), ["three"]);
    assert_eq!(probe.corner(), before);
}

#[gpui::test]
fn tab_goes_through_the_marks_in_the_order_of_the_numbers(cx: &mut TestAppContext) {
    let probe = on_an_image(cx);
    let mut names = Vec::new();
    for _ in 0..4 {
        press_key(probe.cx, "tab");
        names.push(tree(probe.cx).focused_name());
    }
    let marks = names.iter().position(|name| name == "1, one");
    let from = marks.expect("Tab reaches the first mark");
    assert_eq!(names[from..from + 3], ["1, one", "2, two", "3, three"]);
}
