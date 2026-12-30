use std::sync::Arc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Entity, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, RenderImage, Styled, Window, canvas, div, px,
};
use rookery_tokens::{Color, radius};

use super::ImageViewer;
use super::gestures::listen_for_drag;
use crate::appearance::ThemeExt;
use crate::card_frame::round_corners;
use crate::preview::Photo;
use crate::scale::UiScale;

pub(super) struct Block {
    pub core: Bounds<Pixels>,
    pub plate: Bounds<Pixels>,
    pub image: Arc<RenderImage>,
}

pub(super) struct Scene {
    pub photo: Photo,
    pub base: Option<Arc<RenderImage>>,
    pub base_regions: Vec<Bounds<Pixels>>,
    pub place: Bounds<Pixels>,
    pub fits: bool,
    pub blocks: Vec<Block>,
    pub attached: Vec<AnyElement>,
}

fn place_attached(
    viewer: &Entity<ImageViewer>,
    area: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let Some((attach, framing)) = viewer.read_with(cx, |viewer, _| {
        Some((viewer.attach.clone()?, viewer.framing?))
    }) else {
        return Vec::new();
    };
    attach(cx)
        .into_iter()
        .map(|attached| (framing.on_screen(attached.point), attached.element))
        .filter(|(point, _)| area.contains(point))
        .map(|(point, element)| {
            let mut element = div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(element)
                .into_any_element();
            let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
            let corner = Bounds::centered_at(point, size).origin;
            element.prepaint_at(corner, window, cx);
            element
        })
        .collect()
}

fn paint(scene: Scene, area: Bounds<Pixels>, background: Color, window: &mut Window, cx: &mut App) {
    let mask = Some(ContentMask { bounds: area });
    window.with_content_mask(mask, |window| {
        let photo_radius = if scene.fits { radius::CONTROL } else { 0.0 };
        let corners = UiScale::of(window).draw(photo_radius);
        match scene.base {
            Some(base) => {
                for part in scene.base_regions {
                    let _no_gpu_space = window.paint_image(
                        part,
                        scene.place,
                        corners.into(),
                        Arc::clone(&base),
                        0,
                        false,
                    );
                }
            }
            None => scene.photo.paint(scene.place, photo_radius, window),
        }
        for block in scene.blocks {
            let _no_gpu_space = window.paint_image(
                block.core,
                block.plate,
                px(0.0).into(),
                block.image,
                0,
                false,
            );
        }
        round_corners(area, radius::CONTROL, background, window);
        for mut attached in scene.attached {
            attached.paint(window, cx);
        }
    });
}

pub(super) fn viewer_canvas(viewer: Entity<ImageViewer>) -> impl IntoElement {
    let to_paint = viewer.clone();
    canvas(
        move |area, window, cx| {
            let mut scene =
                viewer.update(cx, |viewer, cx| viewer.prepare_frame(area, window, cx))?;
            let mask = Some(ContentMask { bounds: area });
            scene.attached =
                window.with_content_mask(mask, |window| place_attached(&viewer, area, window, cx));
            Some(scene)
        },
        move |area, scene, window, cx| {
            if let Some(scene) = scene {
                let background = (to_paint.read(cx).tone)(&cx.theme());
                paint(scene, area, background, window, cx);
            }
            listen_for_drag(&to_paint, window);
        },
    )
    .size_full()
}
