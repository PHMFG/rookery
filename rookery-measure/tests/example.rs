#[path = "../examples/measure.rs"]
#[expect(dead_code, reason = "the test has its own small library")]
mod measure;

use std::error::Error;
use std::time::Duration;

use rookery_measure::Measurement;

const ITEMS: usize = 300;
const TIME_LIMIT: Duration = Duration::from_secs(120);

fn main() -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    let (library, photos) = measure::prepare(folder.path(), ITEMS)?;
    Measurement::new("album").time_limit(TIME_LIMIT).rehearse(
        move |cx| measure::album::open(library, photos, cx),
        measure::steps,
    )?;
    Ok(())
}
