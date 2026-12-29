#[path = "../../rookery/examples/album.rs"]
#[expect(dead_code, reason = "the measurement opens the window by itself")]
pub mod album;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::App;
use rookery::cli::create_sample;
use rookery::store::Author;
use rookery::ui::ViewMode;
use rookery_measure::{Measurement, Probe};

const SPEEDS: [(&str, f64); 2] = [("steady scroll", 1_500.0), ("fast scroll", 12_000.0)];

pub fn prepare(folder: &Path, items: usize) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let (library, photos) = (folder.join("library"), folder.join("photos"));
    std::fs::create_dir_all(&photos)?;
    create_sample(&library, Author::screen("album"), items, &|_, _| {})?;
    Ok((library, photos))
}

pub async fn steps(probe: &mut Probe) {
    probe.opening().await;
    probe.memory("open").await;
    for (name, points_per_second) in SPEEDS {
        let duration = Duration::from_secs(4);
        probe.scroll(name, points_per_second, duration).await;
    }
    let Some(mosaic) = probe.mosaic() else {
        return;
    };
    let each = Duration::from_secs(1);
    probe
        .act("changing the view", 4, each, move |_, cx| {
            mosaic.update(cx, |mosaic, cx| {
                let other = match mosaic.view() {
                    ViewMode::Mosaic => ViewMode::List,
                    ViewMode::Grid | ViewMode::List => ViewMode::Mosaic,
                };
                mosaic.set_view(other, cx);
            });
        })
        .await;
    probe.memory("at the end").await;
}

fn main() -> Result<(), Box<dyn Error>> {
    let measurement = Measurement::new("album").time_limit(Duration::from_secs(60));
    let (library, photos) = prepare(&std::env::temp_dir().join("album-measure"), 100_000)?;
    let open = move |cx: &mut App| album::open(library, photos, cx);
    if std::env::args().any(|argument| argument == "--rehearse") {
        measurement.rehearse(open, steps)?;
    } else {
        measurement.run(open, steps)?;
    }
    Ok(())
}
