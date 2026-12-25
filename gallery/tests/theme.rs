use std::time::Duration;

use gpui::{
    App, AppContext, AsyncApp, Context, IntoElement, Render, Window, WindowAppearance,
    WindowOptions, WindowingRequest, div,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{Appearance, ThemeExt, follow_system, init, set_appearance, set_color_mode};

const CHECK_FLAG: &str = "--check";
const UNTIL_MACOS_NOTIFIES: Duration = Duration::from_millis(200);

struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn main() {
    if std::env::args().any(|argument| argument == CHECK_FLAG) {
        return check();
    }
    println!("to check the system theme: cargo test -p gallery --test theme -- {CHECK_FLAG}");
}

fn check() {
    gpui_platform::application()
        .with_windowing(WindowingRequest::Headless)
        .run(|cx: &mut App| {
            check_without_choosing_an_appearance(cx);
            set_appearance(cx, Appearance::System);
            cx.spawn(async move |cx| {
                follow(cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

fn check_without_choosing_an_appearance(cx: &mut App) {
    let from_mac = cx.window_appearance();
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    assert_eq!(cx.window_appearance(), from_mac, "init");
    for mode in [ColorMode::Dark, ColorMode::Light] {
        set_color_mode(cx, mode);
        assert_eq!(
            cx.window_appearance(),
            from_mac,
            "set_color_mode with {mode:?}"
        );
    }
    println!("without choosing an appearance, the window keeps the macOS appearance");
}

async fn follow(cx: &mut AsyncApp) {
    let hidden = WindowOptions {
        focus: false,
        show: false,
        ..WindowOptions::default()
    };
    let from_mac = cx.update(|cx| mode(cx));
    println!("macOS is in {from_mac:?}");
    let window = cx
        .update(|cx| {
            cx.open_window(hidden, |window, cx| {
                follow_system(window, cx);
                cx.new(|_| Nothing)
            })
        })
        .await
        .expect("the hidden window opens");
    checked("the window opened", from_mac, cx);
    for appearance in [
        WindowAppearance::Dark,
        WindowAppearance::Light,
        WindowAppearance::Dark,
    ] {
        change_system_appearance(appearance, cx).await;
        let expected = match appearance {
            WindowAppearance::Dark => ColorMode::Dark,
            _ => ColorMode::Light,
        };
        checked("macOS switched", expected, cx);
    }
    window
        .update(cx, |_, _, cx| set_color_mode(cx, ColorMode::Dark))
        .expect("the window is still open");
    change_system_appearance(WindowAppearance::Light, cx).await;
    checked("macOS switched, with a fixed mode", ColorMode::Dark, cx);
    window
        .update(cx, |_, _, cx| set_appearance(cx, Appearance::System))
        .expect("the window is still open");
    checked("back to the system one, right away", from_mac, cx);
    cx.background_executor().timer(UNTIL_MACOS_NOTIFIES).await;
    checked(
        "back to the system one, after the notification",
        from_mac,
        cx,
    );
}

async fn change_system_appearance(appearance: WindowAppearance, cx: &mut AsyncApp) {
    cx.update(|cx| cx.set_window_appearance(Some(appearance)));
    cx.background_executor().timer(UNTIL_MACOS_NOTIFIES).await;
}

fn mode(cx: &App) -> ColorMode {
    cx.theme().mode
}

fn checked(when: &str, expected: ColorMode, cx: &mut AsyncApp) {
    let current = cx.update(|cx| mode(cx));
    assert_eq!(current, expected, "{when}");
    println!("{when}: {current:?}");
}
