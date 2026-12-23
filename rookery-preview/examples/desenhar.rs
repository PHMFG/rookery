use std::error::Error;
use std::path::PathBuf;
use std::time::Instant;

const LADO: u32 = 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let mut argumentos = std::env::args_os().skip(1).map(PathBuf::from);
    let saida = argumentos.next().ok_or("use: desenhar PASTA ARQUIVOS")?;
    for arquivo in argumentos {
        let nome = arquivo
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let inicio = Instant::now();
        match rookery_preview::abrir(&arquivo, LADO) {
            Ok(desenho) => {
                println!(
                    "{nome}: {} × {} em {:.0?}",
                    desenho.largura,
                    desenho.altura,
                    inicio.elapsed()
                );
                desenho.imagem.save(saida.join(format!("{nome}.png")))?;
            }
            Err(falha) => println!("{nome}: {falha}, em {:.0?}", inicio.elapsed()),
        }
    }
    Ok(())
}
