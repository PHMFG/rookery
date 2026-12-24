use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use image::{Rgb, RgbImage};
use rookery_store::{Author, Error, ItemId, Library, PreparedFile, Rating};

const DISTINTAS: usize = 3_000;
const LADO: u32 = 640;
const PASSO_DE_EMBARALHAR: usize = 1_009;
const LOTE: usize = 5_000;
const COISAS: [&str; 10] = [
    "gato", "praia", "rua", "cartaz", "casa", "pássaro", "prato", "tecido", "céu", "letra",
];
const JEITOS: [&str; 7] = [
    "azul",
    "antigo",
    "de manhã",
    "à noite",
    "em pé",
    "de perto",
    "ao sol",
];

pub fn criar_amostra(
    pasta: &Path,
    autor: Author,
    itens: usize,
    progresso: &(dyn Fn(usize, usize) + Sync),
) -> Result<Library, Error> {
    let mut biblioteca = Library::open_or_create(pasta, autor)?;
    let presentes = biblioteca.reader()?.total()?;
    if presentes >= itens {
        return Ok(biblioteca);
    }
    let preparados = desenhar_todas(pasta, itens.min(DISTINTAS), progresso)?;
    let ordem: Vec<&PreparedFile> = (presentes..itens)
        .map(|numero| &preparados[numero * PASSO_DE_EMBARALHAR % preparados.len()])
        .collect();
    for lote in ordem.chunks(LOTE) {
        let guardados = biblioteca.add_prepared(lote.iter().copied())?;
        let novos: Vec<ItemId> = guardados
            .into_iter()
            .map(|guardado| guardado.item())
            .collect();
        organizar(&mut biblioteca, &novos)?;
    }
    Ok(biblioteca)
}

fn organizar(biblioteca: &mut Library, itens: &[ItemId]) -> Result<(), Error> {
    for (numero, parte) in itens.chunks(itens.len().div_ceil(COISAS.len())).enumerate() {
        let coisa = COISAS[numero % COISAS.len()];
        biblioteca.add_tags(parte, &[coisa, JEITOS[numero % JEITOS.len()]])?;
        let pastas = biblioteca.reader()?.folders()?;
        let pasta = match pastas.iter().find(|pasta| pasta.name == coisa) {
            Some(pasta) => pasta.id,
            None => biblioteca.create_folder(coisa, None)?,
        };
        biblioteca.add_to_folder(&parte[..parte.len() / 2], pasta)?;
        biblioteca.set_rating(&parte[..parte.len() / 5], Rating::MAX)?;
    }
    Ok(())
}

fn desenhar_todas(
    pasta: &Path,
    quantas: usize,
    progresso: &(dyn Fn(usize, usize) + Sync),
) -> Result<Vec<PreparedFile>, Error> {
    let oficina = std::env::temp_dir().join(format!("rookery-amostra-{}", std::process::id()));
    fs::create_dir_all(&oficina).map_err(erro_em(&oficina))?;
    let numeros: Vec<usize> = (0..quantas).collect();
    let preparados = rookery_store::in_parallel(&numeros, progresso, |numero| {
        let nome = format!(
            "{} {} {numero:04}.jpg",
            COISAS[numero % COISAS.len()],
            JEITOS[numero % JEITOS.len()]
        );
        let caminho = oficina.join(nome);
        desenhar(*numero)
            .save(&caminho)
            .map_err(|causa| erro_em(&caminho)(std::io::Error::other(causa)))?;
        Library::prepare(pasta, &caminho)
    });
    let limpeza = fs::remove_dir_all(&oficina).map_err(erro_em(&oficina));
    let preparados = preparados.into_iter().collect::<Result<_, _>>()?;
    limpeza?;
    Ok(preparados)
}

fn erro_em(caminho: &Path) -> impl FnOnce(std::io::Error) -> Error {
    let caminho = caminho.to_path_buf();
    move |causa| Error::File {
        path: caminho,
        cause: causa,
    }
}

fn desenhar(numero: usize) -> RgbImage {
    let semente = numero as f32;
    let proporcao = 0.6 + (semente * 0.618_034).fract() * 1.2;
    let altura = (LADO as f32 * proporcao) as u32;
    let tom = (semente * 0.754_877).fract() * TAU;
    let ondas = 2.0 + (semente * 0.569_84).fract() * 9.0;
    let giro = (semente * 0.324_718).fract() * TAU;
    RgbImage::from_fn(LADO, altura, |x, y| {
        let (u, v) = (x as f32 / LADO as f32, y as f32 / LADO as f32);
        let faixa = ((u * giro.cos() + v * giro.sin()) * ondas * TAU).sin();
        let anel = ((u - 0.5).hypot(v - 0.5) * ondas * 9.0 + semente).cos();
        let grao = ((x * 73 + y * 151 + numero as u32 * 31) % 17) as f32 / 170.0;
        let luz = 0.5 + 0.22 * faixa + 0.18 * anel + grao;
        Rgb([0.0, 2.1, 4.2].map(|fase| {
            let cor = 0.55 + 0.45 * (tom + fase + faixa * 0.5).cos();
            (luz * cor * 255.0).clamp(0.0, 255.0) as u8
        }))
    })
}
