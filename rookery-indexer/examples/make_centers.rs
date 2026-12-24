use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use rookery_indexer::{Imagem, Leitor, Modelo, NUMEROS, Vetor};

const AJUDA: &str = "use: centrar PASTA_DO_MODELO PASTA_DE_IMAGENS_VARIADAS";

fn main() -> Result<(), Box<dyn Error>> {
    let mut argumentos = std::env::args_os().skip(1).map(PathBuf::from);
    let modelo = Modelo::sem_centros(&argumentos.next().ok_or(AJUDA)?)?;
    let imagens = argumentos.next().ok_or(AJUDA)?;
    let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("centers");
    let frases = fs::read_to_string(pasta.join("phrases.txt"))?;
    let textos = fs::read_to_string(pasta.join("texts.txt"))?;
    let frases = frases
        .lines()
        .map(|frase| modelo.ler_frase(frase))
        .collect::<Result<Vec<_>, _>>()?;
    let textos = textos
        .lines()
        .filter_map(|linha| linha.split_once('|'))
        .map(|(titulo, texto)| modelo.ler_texto(Some(titulo), texto, &mut || {}))
        .collect::<Result<Vec<_>, _>>()?;
    let imagens = listar(&imagens)?
        .iter()
        .map(|caminho| modelo.ler_imagem(&Imagem::abrir(caminho)?, &mut || {}))
        .collect::<Result<Vec<_>, _>>()?;
    println!(
        "{} frases, {} textos, {} imagens",
        frases.len(),
        textos.len(),
        imagens.len()
    );
    let centros: Vec<u8> = [frases, textos, imagens]
        .iter()
        .flat_map(|vetores| centro(vetores))
        .flat_map(f32::to_le_bytes)
        .collect();
    fs::write(pasta.join("centers.bin"), centros)?;
    Ok(())
}

fn centro(vetores: &[Vetor]) -> Vec<f32> {
    let mut soma = vec![0.0; NUMEROS];
    for vetor in vetores {
        for (total, numero) in soma.iter_mut().zip(vetor.unitario()) {
            *total += numero / vetores.len() as f32;
        }
    }
    soma
}

fn listar(pasta: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut arquivos = Vec::new();
    for entrada in fs::read_dir(pasta)? {
        let caminho = entrada?.path();
        if caminho.is_dir() {
            arquivos.extend(listar(&caminho)?);
        } else {
            arquivos.push(caminho);
        }
    }
    arquivos.sort();
    Ok(arquivos)
}
