use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use rookery_indexer::{DIMENSIONS, DecodedImage, Embedder, Model, Vector};

const USAGE: &str = "use: centrar PASTA_DO_MODELO PASTA_DE_IMAGENS_VARIADAS";

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let model = Model::without_centers(&arguments.next().ok_or(USAGE)?)?;
    let images = arguments.next().ok_or(USAGE)?;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("centers");
    let phrases = fs::read_to_string(folder.join("phrases.txt"))?;
    let texts = fs::read_to_string(folder.join("texts.txt"))?;
    let phrases = phrases
        .lines()
        .map(|phrase| model.embed_phrase(phrase))
        .collect::<Result<Vec<_>, _>>()?;
    let texts = texts
        .lines()
        .filter_map(|line| line.split_once('|'))
        .map(|(title, text)| model.embed_text(Some(title), text, &mut || {}))
        .collect::<Result<Vec<_>, _>>()?;
    let images = list(&images)?
        .iter()
        .map(|path| model.embed_image(&DecodedImage::open(path)?, &mut || {}))
        .collect::<Result<Vec<_>, _>>()?;
    println!(
        "{} frases, {} textos, {} imagens",
        phrases.len(),
        texts.len(),
        images.len()
    );
    let centers: Vec<u8> = [phrases, texts, images]
        .iter()
        .flat_map(|vectors| center(vectors))
        .flat_map(f32::to_le_bytes)
        .collect();
    fs::write(folder.join("centers.bin"), centers)?;
    Ok(())
}

fn center(vectors: &[Vector]) -> Vec<f32> {
    let mut sum = vec![0.0; DIMENSIONS];
    for vector in vectors {
        for (total, number) in sum.iter_mut().zip(vector.unit()) {
            *total += number / vectors.len() as f32;
        }
    }
    sum
}

fn list(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(list(&path)?);
        } else {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}
