use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use objc2_core_foundation::CFRetained;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
    CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
};
use objc2_foundation::{NSDate, NSRunLoop};
use rookery_macos::{Failure, Movie, MovieFile, Precision, VideoFrame};

type Checked = Result<(), Box<dyn Error>>;
type Color = [u8; 3];
type Test = (&'static str, fn() -> Checked);

const PATIENCE: Duration = Duration::from_secs(20);
const ONE_FRAME: Duration = Duration::from_millis(34);
const TOLERANCE: u8 = 6;
const HD: [Color; 12] = [
    [254, 1, 0],
    [0, 255, 1],
    [0, 0, 254],
    [253, 254, 0],
    [0, 253, 254],
    [254, 0, 253],
    [138, 139, 138],
    [254, 254, 254],
    [0, 0, 0],
    [205, 90, 44],
    [45, 130, 205],
    [99, 169, 67],
];
const HDR: [Color; 12] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [0, 255, 255],
    [255, 0, 255],
    [98, 98, 98],
    [255, 255, 255],
    [0, 0, 0],
    [210, 0, 1],
    [0, 90, 178],
    [0, 129, 21],
];

fn main() -> Checked {
    let tests: [Test; 10] = [
        (
            "a_video_in_hd_has_the_colors_macos_gives_it",
            a_video_in_hd_has_the_colors_macos_gives_it,
        ),
        (
            "a_video_in_hdr_has_the_colors_macos_gives_it",
            a_video_in_hdr_has_the_colors_macos_gives_it,
        ),
        (
            "a_video_stored_on_its_side_comes_out_upright",
            a_video_stored_on_its_side_comes_out_upright,
        ),
        (
            "the_frame_has_the_size_asked_for",
            the_frame_has_the_size_asked_for,
        ),
        (
            "an_exact_seek_lands_on_the_frame_of_that_time",
            an_exact_seek_lands_on_the_frame_of_that_time,
        ),
        (
            "playing_moves_the_position_and_pausing_holds_it",
            playing_moves_the_position_and_pausing_holds_it,
        ),
        (
            "a_sound_plays_without_a_picture",
            a_sound_plays_without_a_picture,
        ),
        (
            "a_sound_that_does_not_say_its_duration_is_measured",
            a_sound_that_does_not_say_its_duration_is_measured,
        ),
        (
            "a_file_macos_cannot_play_becomes_a_failure",
            a_file_macos_cannot_play_becomes_a_failure,
        ),
        (
            "a_damaged_video_does_not_close_the_program",
            a_damaged_video_does_not_close_the_program,
        ),
    ];
    let chosen: Vec<String> = std::env::args()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    let mut passed = 0;
    for (name, test) in tests {
        if chosen.is_empty() || chosen.iter().any(|part| name.contains(part.as_str())) {
            let started = Instant::now();
            test().map_err(|error| format!("{name}: {error}"))?;
            println!("test {name} ... ok ({:.0?})", started.elapsed());
            passed += 1;
        }
    }
    println!("\ntest result: ok. {passed} passed; 0 failed");
    Ok(())
}

fn a_video_in_hd_has_the_colors_macos_gives_it() -> Checked {
    let bars = across(&frame_at("colors.mp4", 384, Duration::from_millis(500))?)?;
    assert_close(&bars, &HD);
    Ok(())
}

fn a_video_in_hdr_has_the_colors_macos_gives_it() -> Checked {
    let bars = across(&frame_at(
        "colors-hdr.mov",
        384,
        Duration::from_millis(500),
    )?)?;
    assert_close(&bars, &HDR);
    Ok(())
}

fn a_video_stored_on_its_side_comes_out_upright() -> Checked {
    for (name, colors) in [("colors-turned.mov", HD), ("colors-hdr-turned.mov", HDR)] {
        assert_eq!(
            MovieFile::open(&movie(name), PATIENCE)?.dimensions(),
            Some((216, 384)),
            "{name}"
        );
        let frame = frame_at(name, 384, Duration::from_millis(500))?;
        assert_eq!(size(&frame), (216, 384), "{name}");
        assert_close(&down(&frame)?, &colors);
    }
    Ok(())
}

fn the_frame_has_the_size_asked_for() -> Checked {
    let file = MovieFile::open(&movie("colors.mp4"), PATIENCE)?;
    let mut playing = Movie::new(&file, 192)?;
    assert_eq!(size(&wait_for_frame(&playing)?), (192, 108));
    playing.resize(96);
    assert_eq!(size(&wait_for_frame(&playing)?), (96, 54));
    playing.resize(10_000);
    assert_eq!(size(&wait_for_frame(&playing)?), (384, 216));
    Ok(())
}

fn an_exact_seek_lands_on_the_frame_of_that_time() -> Checked {
    let file = MovieFile::open(&movie("steps.mp4"), PATIENCE)?;
    assert_eq!(file.duration().as_secs(), 4);
    let playing = Movie::new(&file, 192)?;
    wait_for_frame(&playing)?;
    let mut last = 0;
    for step in 1..8 {
        let asked = Duration::from_millis(500 * step + 250);
        playing.seek(asked, Precision::Exact);
        let frame = wait_for_frame(&playing)?;
        assert!(
            frame.shown_at().abs_diff(asked) <= ONE_FRAME,
            "asked for {asked:?}, came {:?}",
            frame.shown_at()
        );
        let [gray, ..] = across(&frame)?[0];
        assert!(gray > last + 10, "step {step}: {gray} after {last}");
        last = gray;
    }
    Ok(())
}

fn playing_moves_the_position_and_pausing_holds_it() -> Checked {
    let file = MovieFile::open(&movie("steps.mp4"), PATIENCE)?;
    let playing = Movie::new(&file, 192)?;
    playing.set_muted(true);
    assert!(!playing.is_playing());
    playing.play();
    assert!(playing.is_playing());
    until(|| playing.position() > Duration::from_millis(300))?;
    playing.pause();
    assert!(!playing.is_playing());
    let held = playing.position();
    wait(Duration::from_millis(300));
    assert!(playing.position().abs_diff(held) < ONE_FRAME);
    Ok(())
}

fn a_sound_plays_without_a_picture() -> Checked {
    let file = MovieFile::open(&movie("tone.m4a"), PATIENCE)?;
    assert_eq!((file.dimensions(), file.has_sound()), (None, true));
    let playing = Movie::new(&file, 192)?;
    playing.set_muted(true);
    playing.play();
    until(|| playing.position() > Duration::from_millis(200))?;
    assert_eq!(playing.next_frame(), None);
    until(|| !playing.is_playing())?;
    assert!(playing.position() >= Duration::from_millis(900));
    Ok(())
}

fn a_sound_that_does_not_say_its_duration_is_measured() -> Checked {
    const QUIET: ([u8; 4], usize) = ([0xFF, 0xF3, 0x10, 0xC4], 26);
    const LOUD: ([u8; 4], usize) = ([0xFF, 0xF3, 0xE0, 0xC4], 522);
    const SECONDS_IN_A_PIECE: f64 = 576.0 / 22_050.0;
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("uneven.mp3");
    let sound: Vec<u8> = [QUIET; 200]
        .into_iter()
        .chain([LOUD; 200])
        .flat_map(|(header, bytes)| {
            let mut piece = vec![0; bytes];
            piece[..header.len()].copy_from_slice(&header);
            piece
        })
        .collect();
    fs::write(&path, sound)?;
    let duration = MovieFile::open(&path, PATIENCE)?.duration();
    let real = Duration::from_secs_f64(400.0 * SECONDS_IN_A_PIECE);
    assert!(
        duration.abs_diff(real) < Duration::from_millis(100),
        "{duration:?}, and not {real:?}"
    );
    Ok(())
}

fn a_file_macos_cannot_play_becomes_a_failure() -> Checked {
    let folder = tempfile::tempdir()?;
    let whole = fs::read(movie("steps.mp4"))?;
    let missing = folder.path().join("missing.mp4");
    let half = folder.path().join("half.mp4");
    fs::write(&half, &whole[..whole.len() / 2])?;
    let text = folder.path().join("text.mp4");
    fs::write(&text, "this is not a video")?;
    for path in [missing, half, text] {
        let failure = MovieFile::open(&path, PATIENCE).err();
        assert!(
            matches!(failure, Some(Failure::NotPlayable(_))),
            "{}: {failure:?}",
            path.display()
        );
    }
    Ok(())
}

fn a_damaged_video_does_not_close_the_program() -> Checked {
    let folder = tempfile::tempdir()?;
    let whole = fs::read(movie("steps.mp4"))?;
    for round in 0..12 {
        let mut damaged = whole.clone();
        for place in (round * 7 + 40..damaged.len()).step_by(97 * (round + 1)) {
            damaged[place] = damaged[place].wrapping_mul(31).wrapping_add(7);
        }
        let path = folder.path().join(format!("{round}.mp4"));
        fs::write(&path, damaged)?;
        let Ok(file) = MovieFile::open(&path, PATIENCE) else {
            continue;
        };
        let playing = Movie::new(&file, 192)?;
        playing.set_muted(true);
        playing.play();
        wait(Duration::from_millis(150));
        playing.seek(Duration::from_secs(3), Precision::Exact);
        wait(Duration::from_millis(50));
        let _frame_or_failure = (playing.next_frame(), playing.failure());
    }
    Ok(())
}

fn movie(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/movies")
        .join(name)
}

fn frame_at(name: &str, side: u32, at: Duration) -> Result<VideoFrame, Box<dyn Error>> {
    let playing = Movie::new(&MovieFile::open(&movie(name), PATIENCE)?, side)?;
    playing.seek(at, Precision::Exact);
    wait_for_frame(&playing)
}

fn wait_for_frame(playing: &Movie) -> Result<VideoFrame, Box<dyn Error>> {
    let mut frame = None;
    until(|| {
        frame = playing.next_frame();
        frame.is_some()
    })?;
    frame.ok_or_else(|| "no frame".into())
}

fn until(mut done: impl FnMut() -> bool) -> Checked {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > PATIENCE {
            return Err("it took too long".into());
        }
        wait(Duration::from_millis(5));
    }
    Ok(())
}

fn wait(time: Duration) {
    NSRunLoop::currentRunLoop()
        .runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(time.as_secs_f64()));
}

fn size(frame: &VideoFrame) -> (usize, usize) {
    let pixels: CFRetained<CVPixelBuffer> = frame.clone().into();
    (
        CVPixelBufferGetWidth(&pixels),
        CVPixelBufferGetHeight(&pixels),
    )
}

fn across(frame: &VideoFrame) -> Result<[Color; 12], Box<dyn Error>> {
    let (width, height) = size(frame);
    as_the_window_paints(
        frame,
        std::array::from_fn(|bar| (width * (2 * bar + 1) / 24, height / 2)),
    )
}

fn down(frame: &VideoFrame) -> Result<[Color; 12], Box<dyn Error>> {
    let (width, height) = size(frame);
    as_the_window_paints(
        frame,
        std::array::from_fn(|bar| (width / 2, height * (2 * bar + 1) / 24)),
    )
}

#[expect(
    unsafe_code,
    reason = "the pixels of a frame are only read through C calls, while it is locked"
)]
fn as_the_window_paints(
    frame: &VideoFrame,
    places: [(usize, usize); 12],
) -> Result<[Color; 12], Box<dyn Error>> {
    let pixels: CFRetained<CVPixelBuffer> = frame.clone().into();
    if unsafe { CVPixelBufferLockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly) } != 0 {
        return Err("the frame could not be locked".into());
    }
    let sample = |plane: usize, offset: usize, line: usize| unsafe {
        let start = CVPixelBufferGetBaseAddressOfPlane(&pixels, plane).cast::<u8>();
        let bytes_per_row = CVPixelBufferGetBytesPerRowOfPlane(&pixels, plane);
        f32::from(*start.add(line * bytes_per_row + offset)) / 255.0
    };
    let colors = places.map(|(x, y)| {
        let light = sample(0, x, y);
        let blue = sample(1, x / 2 * 2, y / 2) - 0.5;
        let red = sample(1, x / 2 * 2 + 1, y / 2) - 0.5;
        [
            light + 1.402 * red,
            light - 0.3441 * blue - 0.7141 * red,
            light + 1.772 * blue,
        ]
        .map(|channel| (channel * 255.0).round() as u8)
    });
    unsafe { CVPixelBufferUnlockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly) };
    Ok(colors)
}

fn assert_close(seen: &[Color; 12], expected: &[Color; 12]) {
    let farthest = seen
        .iter()
        .flatten()
        .zip(expected.iter().flatten())
        .map(|(one, other)| one.abs_diff(*other))
        .max();
    assert!(
        farthest <= Some(TOLERANCE),
        "seen {seen:?}, expected {expected:?}"
    );
}
