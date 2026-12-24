use std::error::Error;
use std::path::PathBuf;
use std::time::Instant;

const SIDE: u32 = 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let output = arguments.next().ok_or("use: desenhar PASTA ARQUIVOS")?;
    for file in arguments {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let start = Instant::now();
        match rookery_preview::open(&file, SIDE) {
            Ok(drawing) => {
                println!(
                    "{name}: {} × {} em {:.0?}",
                    drawing.width,
                    drawing.height,
                    start.elapsed()
                );
                drawing.image.save(output.join(format!("{name}.png")))?;
            }
            Err(failure) => println!("{name}: {failure}, em {:.0?}", start.elapsed()),
        }
    }
    Ok(())
}
