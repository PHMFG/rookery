Plays a video or a sound in the app's window, with what macOS already has. The app gives the path of the file, and this package reads it off the thread of the screen.

It comes in the `rookery` package, turned on by the `media` feature.

# Play a file

`Player` is what plays. `VideoView`, `AudioView`, and `PlaybackBar` are where it shows. They are apart so that a title or a shortcut of the app can talk to the same `Player`. This is a whole app, which opens the file given in the command line:

```no_run
use std::path::PathBuf;

use gpui::{
    AnyView, App, AppContext, Context, Entity, IntoElement, ParentElement, QuitMode, Render,
    Styled, Window, WindowOptions, div, px,
};
use rookery_media::{AudioView, PlaybackBar, Player, PlayerEvent, VideoView};
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{Stage, ThemeExt, init, to_hsla};

struct Screen {
    name: String,
    content: Option<AnyView>,
    bar: Option<Entity<PlaybackBar>>,
}

impl Screen {
    fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let player = cx.new(Player::new);
        cx.subscribe(&player, Self::hear).detach();
        player.update(cx, |player, cx| player.open(path, cx));
        Self {
            name,
            content: None,
            bar: None,
        }
    }

    fn hear(&mut self, player: Entity<Player>, event: &PlayerEvent, cx: &mut Context<Self>) {
        let name = self.name.clone();
        let has_picture = player.read(cx).dimensions().is_some();
        match event {
            PlayerEvent::Ended => return,
            PlayerEvent::Opened if !has_picture => {
                self.content = Some(cx.new(|cx| AudioView::new(name, player, cx)).into());
            }
            PlayerEvent::Opened | PlayerEvent::Failed(_) => {
                self.bar = Some(cx.new(|cx| PlaybackBar::new(player.clone(), cx)));
                self.content = Some(cx.new(|cx| VideoView::new(name, player, cx)).into());
            }
        }
        cx.notify();
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .p(px(space::S16))
            .bg(to_hsla(cx.theme().background.panel))
            .child(div().flex_1().min_h_0().children(self.content.clone()))
            .children(self.bar.clone())
    }
}

fn open(path: PathBuf, cx: &mut App) {
    if let Err(error) = init(cx, Brand::NEUTRAL, ColorMode::Dark) {
        eprintln!("{error}");
        return cx.quit();
    }
    cx.open_window(WindowOptions::default(), |window, cx| {
        let screen = cx.new(|cx| Screen::new(path, cx));
        cx.new(|cx| Stage::new(screen, window, cx))
    })
    .detach();
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        return eprintln!("usage: player FILE");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(path.into(), cx));
}
```

To see it: `cargo run --release -p rookery-media --example player -- FILE`.

# Player

- **`open` returns at once.** `play`, called before the file is ready, waits for it. From `PlayerEvent::Opened` on, `is_open` answers yes, and `duration`, `dimensions`, and `has_sound` can be read. Opening another file closes the one before.
- **`close` gives back the memory** and stops the sound. Dropping the `Player` does the same. Call it when the person leaves the video, and keep only one `Player` open at a time.
- **`play`, `pause`, and `toggle`** act at once, and `is_playing` says what the person chose. `position` is the time of now. At the end the player stops, sends `PlayerEvent::Ended`, and the next `play` starts from the beginning.
- **`seek` goes to a time.** While the person drags, use `Precision::Nearby`, which is quick and may land seconds away. When they let go, use `Precision::Exact`, which lands on the frame of that time. Calls that arrive while it is still going to a place do not pile up: only the last one counts.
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

`PlaybackBar` has the play button, the time, and the sound button, which only appears when the file has sound. It takes the width it is given, and fits in 344 points. Put it wherever the design asks, below the video or over the panel. While the file is not open, it stays in place, turned off.

The app doesn't need to do anything else: the bar talks to the `Player`. To make another bar, call `scrub` while the person drags. It pauses, follows the hand with quick jumps, and lands on the exact frame a quarter of a second after the last call, playing again if it was playing.

# Sound

`AudioView` shows the name of the sound with its own `PlaybackBar`. `cover` draws an image of the app in the place of the drawing, such as the cover of the album.

# Keys

They work when the video, the sound, or the bar has the focus:

| Key | What it does |
| :- | :- |
| Space, K | Plays or pauses |
| J | Goes back 10 seconds |
| L | Goes forward 10 seconds |

The arrows stay with the app, for going to the next item. Only the time of the bar uses them, when it has the focus: one second at a time, or ten with Shift.

# What plays

What macOS plays:

- **Video:** MP4, MOV, and M4V, with H.264, HEVC, or ProRes, in HDR too. WebM, MKV, and AVI do not play.
- **Sound:** M4A, MP3, WAV, AIFF, FLAC, and Ogg with Opus or Vorbis.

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
