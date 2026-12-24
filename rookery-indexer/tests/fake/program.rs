use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use rookery_indexer::{DIMENSIONS, DecodedImage, Embedder, Failure, Vector, run_program};

const MEANINGS: [&[&str]; 3] = [
    &["gato", "gatos", "felino"],
    &["carro", "carros", "automóvel"],
    &["praia", "mar", "areia"],
];

fn main() -> ExitCode {
    run_program(|folder| {
        if !folder.exists() {
            return Err(Failure::ModelMissing);
        }
        record(&folder.join("aberturas"))?;
        Ok(Box::new(FakeEmbedder {
            folder: folder.to_path_buf(),
        }))
    })
}

struct FakeEmbedder {
    folder: PathBuf,
}

impl Embedder for FakeEmbedder {
    fn embed_phrase(&self, phrase: &str) -> Result<Vector, Failure> {
        match phrase {
            "derrubar" => std::process::exit(9),
            "travar" => thread::sleep(Duration::from_secs(3600)),
            _ => {}
        }
        Ok(vector(phrase))
    }

    fn embed_text(
        &self,
        title: Option<&str>,
        text: &str,
        pause: &mut dyn FnMut(),
    ) -> Result<Vector, Failure> {
        self.take_time(pause)?;
        if text == "derrubar" {
            std::process::exit(9);
        }
        Ok(vector(&format!("{} {text}", title.unwrap_or_default())))
    }

    fn embed_image(
        &self,
        image: &DecodedImage,
        pause: &mut dyn FnMut(),
    ) -> Result<Vector, Failure> {
        self.take_time(pause)?;
        let average = |channel| {
            let channel = image.colors().iter().skip(channel).step_by(3);
            channel.map(|color| u64::from(*color)).sum::<u64>()
        };
        let [red, green, blue] = [0, 1, 2].map(average);
        Ok(if red > green && red > blue {
            vector("carro")
        } else if blue > green {
            vector("praia")
        } else {
            vector("gato")
        })
    }
}

impl FakeEmbedder {
    fn take_time(&self, pause: &mut dyn FnMut()) -> Result<(), Failure> {
        record(&self.folder.join("leituras"))?;
        let steps = fs::read_to_string(self.folder.join("passos"))
            .ok()
            .and_then(|steps| steps.trim().parse().ok())
            .unwrap_or(0);
        for _ in 0..steps {
            thread::sleep(Duration::from_millis(10));
            pause();
        }
        Ok(())
    }
}

fn record(path: &Path) -> Result<(), Failure> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| writeln!(file, "{}", std::process::id()))
        .map_err(|cause| Failure::Model(cause.to_string()))
}

fn vector(text: &str) -> Vector {
    let mut numbers = vec![0.01; DIMENSIONS];
    for word in text.split_whitespace() {
        let meaning = MEANINGS.iter().position(|meaning| meaning.contains(&word));
        let slot = meaning.unwrap_or_else(|| {
            let sum: usize = word.bytes().map(usize::from).sum();
            MEANINGS.len() + sum % (256 - MEANINGS.len())
        });
        numbers[slot] += 1.0;
    }
    Vector::new(&numbers).expect("os números do leitor falso são finitos")
}
