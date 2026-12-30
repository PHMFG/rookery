use gpui::{App, Bounds, Pixels, Window, size};
use rookery_tokens::{Color, height};

use crate::appearance::ThemeExt;
use crate::icon::Icon;
use crate::image::Thumbnail;
use crate::motion::painting::paint_plain;
use crate::scale::UiScale;

const PHOTO_PER_ICON: f32 = 4.0;

#[derive(Clone)]
pub(crate) enum Picture {
    Color,
    Icon(Icon),
    Image(Thumbnail),
}

impl Picture {
    pub fn image(&self) -> Option<&Thumbnail> {
        match self {
            Self::Image(image) => Some(image),
            Self::Color | Self::Icon(_) => None,
        }
    }

    pub fn into_image(self) -> Option<Thumbnail> {
        match self {
            Self::Image(image) => Some(image),
            Self::Color | Self::Icon(_) => None,
        }
    }

    pub fn arrives(&self) -> bool {
        !matches!(self, Self::Color)
    }

    pub fn background(&self, color: Color, cx: &App) -> Color {
        match self {
            Self::Icon(_) => cx.theme().background.control,
            Self::Color | Self::Image(_) => color,
        }
    }

    pub fn paint(
        &self,
        photo: Bounds<Pixels>,
        radius: f32,
        color: Color,
        window: &mut Window,
        cx: &App,
    ) {
        if let Self::Image(image) = self {
            let _no_gpu_space = window.paint_image(
                photo,
                image.plate_covering(photo),
                UiScale::of(window).draw(radius).into(),
                image.plate.clone(),
                0,
                false,
            );
            return;
        }
        paint_plain(photo, radius, self.background(color, cx), window);
        if let Self::Icon(icon) = self {
            icon.paint(
                icon_in(photo, UiScale::of(window)),
                cx.theme().text.weak,
                window,
                cx,
            );
        }
    }
}

fn icon_in(photo: Bounds<Pixels>, scale: UiScale) -> Bounds<Pixels> {
    let smaller = scale.points(photo.size.width.min(photo.size.height));
    let times = (smaller / PHOTO_PER_ICON / height::ICON).floor().max(1.0);
    let side = scale.draw(height::ICON * times);
    Bounds::centered_at(photo.center(), size(side, side))
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::*;

    #[test]
    fn the_icon_grows_in_whole_steps_and_stays_in_the_middle() {
        for ((width, height), side) in [
            ((40.0, 28.0), 20.0),
            ((40.0, 10.0), 20.0),
            ((159.0, 300.0), 20.0),
            ((184.0, 184.0), 40.0),
            ((400.0, 250.0), 60.0),
        ] {
            let photo = Bounds::new(point(px(7.0), px(9.0)), size(px(width), px(height)));
            let icon = icon_in(photo, UiScale::default());
            assert_eq!(icon.size, size(px(side), px(side)), "{width} x {height}");
            assert_eq!(icon.center(), photo.center(), "{width} x {height}");
        }
    }
}
