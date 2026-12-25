#[path = "album.rs"]
#[expect(dead_code, reason = "the photo does not go through the album window")]
mod album;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{Motion, init, set_color_mode, set_motion};

const ROUNDS: usize = 60;
const PAUSE: Duration = Duration::from_millis(5);
const STEP: Duration = Duration::from_millis(100);

fn settle(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Result<(), Box<dyn Error>> {
    for _ in 0..ROUNDS {
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn capture(library: PathBuf, photos: PathBuf, output: &str) -> Result<(), Box<dyn Error>> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))?;
    cx.update(|cx| set_motion(cx, Motion::Reduced));
    let window = cx
        .open_window(size(px(1200.0), px(760.0)), |window, cx| {
            album::root(library, photos, window, cx)
        })?
        .into();
    for (mode, name) in [(ColorMode::Light, "light"), (ColorMode::Dark, "dark")] {
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-{name}.png"))?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [library, photos, output] = paths.as_slice() else {
        return Err("usage: photo LIBRARY PHOTOS OUTPUT".into());
    };
    capture(library.into(), photos.into(), output)
}
