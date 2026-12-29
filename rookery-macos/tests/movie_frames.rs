use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rookery_macos::{Failure, MovieFile, MovieFrame, movie_frames};

type Checked = Result<(), Box<dyn Error>>;

const PATIENCE: Duration = Duration::from_secs(20);
const TOLERANCE: u8 = 8;
const FIRST_BARS: [[u8; 3]; 6] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [0, 255, 255],
    [255, 0, 255],
];

fn movie(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/movies")
        .join(name)
}

fn frames(name: &str, moments: &[u64], side: u32) -> Result<Vec<MovieFrame>, Failure> {
    let file = MovieFile::open(&movie(name), PATIENCE)?;
    let moments = moments.iter().copied().map(Duration::from_millis);
    movie_frames(&file, moments, side, PATIENCE).collect()
}

fn color_at(frame: &MovieFrame, x: u32, y: u32) -> [u8; 3] {
    let start = (y * frame.bitmap.width + x) as usize * 4;
    [0, 1, 2].map(|channel| frame.bitmap.rgba[start + channel])
}

#[test]
fn each_moment_brings_its_own_frame_in_any_order() -> Checked {
    let moments = [3250, 250, 1750, 2750, 1250];
    let frames = frames("steps.mp4", &moments, 96)?;
    let mut seen: Vec<_> = moments.iter().zip(&frames).collect();
    for (asked, frame) in &seen {
        let late = Duration::from_millis(**asked).checked_sub(frame.shown_at);
        assert!(
            late < Some(Duration::from_millis(34)) && late.is_some(),
            "{asked} {:?}",
            frame.shown_at
        );
    }
    seen.sort_by_key(|(asked, _)| **asked);
    let grays: Vec<u8> = seen
        .iter()
        .map(|(_, frame)| color_at(frame, 4, 4)[0])
        .collect();
    assert!(
        grays.is_sorted_by(|one, next| one + 10 < *next),
        "{grays:?}"
    );
    Ok(())
}

#[test]
fn a_moment_after_the_end_brings_the_last_frame() -> Checked {
    let [end, after] = &frames("steps.mp4", &[4_000, 60_000], 96)?[..] else {
        return Err("two frames were asked for".into());
    };
    assert_eq!(end, after);
    assert_eq!(end.shown_at.as_millis(), 3_966);
    Ok(())
}

#[test]
fn a_sound_longer_than_the_picture_still_brings_the_first_and_the_last_frames() -> Checked {
    let moments = [0, 500, 1_000, 1_980, 2_000, 2_500, 3_000, 60_000];
    let frames = frames("late-picture.mp4", &moments, 96)?;
    let (before, after) = frames.split_at(3);
    assert!(before.iter().all(|frame| *frame == before[0]));
    assert!(after.iter().all(|frame| *frame == after[0]));
    let shown_at = [before[0].shown_at, after[0].shown_at].map(|at| at.as_millis());
    assert_eq!(shown_at, [1_000, 1_966]);
    Ok(())
}

#[test]
fn the_frame_is_upright_fits_the_side_and_keeps_the_colors() -> Checked {
    for name in [
        "colors.mp4",
        "colors-hdr.mov",
        "colors-turned.mov",
        "colors-hdr-turned.mov",
    ] {
        let frame = &frames(name, &[500], 192)?[0];
        let (width, height) = (frame.bitmap.width, frame.bitmap.height);
        let turned = name.contains("turned");
        assert_eq!(
            (width, height),
            if turned { (108, 192) } else { (192, 108) }
        );
        for (number, expected) in (0..).zip(FIRST_BARS) {
            let along = number * 16 + 8;
            let seen = if turned {
                color_at(frame, width / 2, along)
            } else {
                color_at(frame, along, height / 2)
            };
            let farthest = seen.iter().zip(expected).map(|(a, b)| a.abs_diff(b)).max();
            assert!(farthest <= Some(TOLERANCE), "{name} {number}: {seen:?}");
        }
    }
    Ok(())
}

#[test]
fn a_file_without_pictures_or_damaged_brings_a_failure_for_each_moment() -> Checked {
    let folder = tempfile::tempdir()?;
    let damaged = folder.path().join("damaged.mp4");
    let mut data = fs::read(movie("steps.mp4"))?;
    for place in (200..data.len() * 2 / 3).step_by(5) {
        data[place] = !data[place];
    }
    fs::write(&damaged, data)?;
    for path in [movie("tone.m4a"), damaged] {
        let Ok(file) = MovieFile::open(&path, PATIENCE) else {
            continue;
        };
        let moments = [Duration::ZERO, Duration::from_secs(1)];
        let answers: Vec<_> = movie_frames(&file, moments, 96, PATIENCE).collect();
        assert_eq!(answers.len(), 2);
        let refused = |answer: &Result<_, _>| matches!(answer, Err(Failure::NotPlayable(_)));
        assert!(answers.iter().all(refused), "{}", path.display());
    }
    Ok(())
}
