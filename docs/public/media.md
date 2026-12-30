Plays a video in the app's window, and turns a 3D model, with what macOS already has. The app gives the path of the file, and this package reads it off the thread of the screen.

It comes in the `rookery` package, turned on by the `media` feature.

# Play a video

`Player` is what plays, and `VideoView` is where it shows. They are apart so that a bar, a title, or a shortcut of the app can talk to the same `Player`:

```no_run
use std::path::PathBuf;

use gpui::{App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_media::{Player, PlayerEvent, VideoView};

struct Screen {
    video: Entity<VideoView>,
}

impl Screen {
    fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let player = cx.new(Player::new);
        cx.subscribe(&player, |_, _, event: &PlayerEvent, _| match event {
            PlayerEvent::Opened => println!("ready"),
            PlayerEvent::Ended => println!("it reached the end"),
            PlayerEvent::Failed(cause) => println!("{cause}"),
        })
        .detach();
        player.update(cx, |player, cx| {
            player.open(path, cx);
            player.play(cx);
        });
        Self {
            video: cx.new(|cx| VideoView::new("Waves at sunset", player, cx)),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.video.clone())
    }
}

fn open(path: PathBuf, cx: &mut App) -> Entity<Screen> {
    cx.new(|cx| Screen::new(path, cx))
}
```

# Player

- **`open` returns at once.** `play`, called before the file is ready, waits for it. From `PlayerEvent::Opened` on, `is_open` answers yes, and `duration`, `dimensions`, and `has_sound` can be read. Opening another file closes the one before.
- **`close` gives back the memory** and stops the sound. Dropping the `Player` does the same. Call it when the person leaves the video, and keep only one `Player` open at a time.
- **`play`, `pause`, and `toggle`** act at once, and `is_playing` says what the person chose. `position` is the time of now. At the end the player stops, sends `PlayerEvent::Ended`, and the next `play` starts from the beginning.
- **`seek` goes to a time.** `Precision::Exact` lands on the frame of that time. `Precision::Nearby` is quicker, and may land seconds away. For a person dragging, use `hold`, `scrub`, and `let_go`, explained with the [playback bar](#playback-bar). Calls that arrive while it is still going to a place do not pile up: only the last one counts.
- **`set_muted`** also works before the file is ready, and stays for the next file. `is_muted` says how it is.
- **When it can't play**, `failure` has the reason, the player sends `PlayerEvent::Failed`, and the view says that the video can't play. The app keeps running.

`Player` notifies whoever observes it ten times per second while it plays, which is enough for a clock or a bar.

# Video

`VideoView` takes the size of what is around it, and shows the whole video in the middle, with round corners. A click plays or pauses. The first argument is what the screen reader says.

## Show an image while it opens

`placeholder` draws what the app wants until the first frame is ready. Use the preview the app already has, so that the change doesn't blink:

```no_run
use std::sync::Arc;

use gpui::{Context, Entity, ObjectFit, RenderImage, Styled, StyledImage, img};
use rookery_media::{Player, VideoView};

fn view(preview: Arc<RenderImage>, player: Entity<Player>, cx: &mut Context<VideoView>) -> VideoView {
    VideoView::new("Waves at sunset", player, cx).placeholder(move |_, _| {
        img(preview.clone()).size_full().object_fit(ObjectFit::Contain)
    })
}
```

The round corners are made with the color around the video. If the view is not on the panel of the theme, say which color it is on, with `with_background(|theme| theme.background.window)`.

# Playback bar

`PlaybackBar` has the play button, the time, and the sound button, which only appears when the file has sound. It takes the width it is given, and fits in 344 points at the standard text size. Put it wherever the design asks, below the video or over the panel. While the file is not open, it stays in place, turned off.

The app doesn't need to do anything else: the bar talks to the `Player`. To make another bar, tell the `Player` what the hand does:

- **`hold`** when the person presses. The time stops, and `PlayerEvent::Ended` is not sent, even with the hand resting at the end.
- **`scrub`** at each place. It follows the hand with quick jumps, and lands on the exact frame when the hand rests for a quarter of a second.
- **`let_go`** when they release, also outside the bar. It lands on the exact frame, and plays again if it was playing. Call it too when the app hides a bar that it keeps, because the hand may be on it.

`scrub` alone is for the keyboard: it lands by itself a quarter of a second after the last call.

# 3D models

`ModelViewer` shows a GLB or glTF model that the person turns. It draws with the graphics card, and only when something changes. This is a whole app:

```no_run
use std::path::PathBuf;

use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery_media::{ModelSource, ModelViewer};
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{Stage, ThemeExt, init, scaled, to_hsla};

struct Screen {
    viewer: Entity<ModelViewer>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(scaled(space::S16))
            .bg(to_hsla(cx.theme().background.panel))
            .child(self.viewer.clone())
    }
}

fn source(path: PathBuf) -> ModelSource {
    let is_model = path
        .extension()
        .is_some_and(|extension| extension == "glb" || extension == "gltf");
    if is_model {
        ModelSource::Model(path)
    } else {
        ModelSource::Texture(path)
    }
}

fn open(path: PathBuf, cx: &mut App) {
    if let Err(failure) = init(cx, Brand::NEUTRAL, ColorMode::Light) {
        eprintln!("{failure}");
        return cx.quit();
    }
    cx.open_window(WindowOptions::default(), |window, cx| {
        let viewer = cx.new(|cx| ModelViewer::new("The model", source(path), cx));
        let screen = cx.new(|_| Screen { viewer });
        cx.new(|cx| Stage::new(screen, window, cx))
    })
    .detach();
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        return eprintln!("usage: model FILE");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(path.into(), cx));
}
```

To see it: `cargo run --release -p rookery-media --example model -- FILE`.

- **`ModelSource::Texture`** shows an image as the skin of a ball, to see how a texture looks on something round. The app decides which images are textures.
- **It opens by itself**, off the thread of the screen, the first time it is drawn, and sends `ModelEvent::Ready` or `ModelEvent::Failed` with the reason. `is_ready` says how it is. Dropping it halfway stops the reading.
- **`turn` and `turn_back`** are for the buttons and the menu of the app. `turn` takes radians, and `angle` says where it is now.
- It takes the size of what is around it, and the whole model fits at any angle. If it is not on the panel of the theme, use `with_background`, as in the video.
- `ModelViewer::prepare` gets the graphics card ready. Call it once when the app opens, so that the first model doesn't wait for it.

## On a small card

In a grid, show the still image that `Model::draw` of `rookery-preview` makes, and create a `ModelViewer` only when the mouse enters the card. Drop it when the mouse leaves. The first frame has the framing of the still image, so nothing jumps, and `TurnedBy::Moving` leaves the rest to the item: clicks, dragging, the keyboard, and the screen reader:

```no_run
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Context, ObjectFit, RenderImage, Styled, StyledImage, img};
use rookery_media::{ModelSource, ModelViewer, TurnedBy};

fn on_the_card(path: PathBuf, still: Arc<RenderImage>, cx: &mut Context<ModelViewer>) -> ModelViewer {
    ModelViewer::new("Chair", ModelSource::Model(path), cx)
        .turned_by(TurnedBy::Moving)
        .placeholder(move |_, _| img(still.clone()).size_full().object_fit(ObjectFit::Contain))
}
```

If the file doesn't open, the placeholder stays.

# Keys

They work when the video or the bar has the focus:

| Key | What it does |
| :- | :- |
| Space, K | Plays or pauses |
| J | Goes back 10 seconds |
| L | Goes forward 10 seconds |

And on a 3D model:

| Key | What it does |
| :- | :- |
| Shift with an arrow | Turns it 15 degrees |
| 0 | Goes back to the angle it opened with, like a double click |

The arrows alone stay with the app, for going to the next item. Only the time of the bar uses them, when it has the focus: one second at a time, or ten with Shift. In a file of less than a minute, it is a tenth of a second, or one second.

# What plays

What macOS plays:

- **Video:** MP4, MOV, and M4V, with H.264, HEVC, or ProRes, in HDR too. WebM, MKV, and AVI do not play.
- **3D:** GLB and glTF, without animation, and without Draco or meshopt compression. A texture is any image that macOS opens.

The colors are the ones macOS gives the video in sRGB. One limit is known: in old videos in standard definition, pure green and pure cyan come out stronger than macOS shows them.

# A window without the focus

GPUI draws a window that is not in front at about 30 frames per second, and a video at 60 loses frames there. If the video should stay smooth while the person works in another app, open the window with `inactive_frame_interval` at `None`:

```no_run
use gpui::WindowOptions;

let options = WindowOptions {
    inactive_frame_interval: None,
    ..WindowOptions::default()
};
```
