use std::f32::consts::TAU;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use image::{Rgb, RgbImage};
use rookery_store::{Biblioteca, Erro, Preparado};

const DISTINTAS: usize = 3_000;
const LADO: u32 = 640;
const PASSO_DE_EMBARALHAR: usize = 1_009;

pub(crate) fn criar_se_faltar(pasta: &Path, itens: usize) -> Result<(), Erro> {
    let mut biblioteca = Biblioteca::abrir(pasta)?;
    let guardados = biblioteca.leitor()?.quantos()?;
    if guardados >= itens {
        return Ok(());
    }
    let preparados = preparar(pasta)?;
    let ordem = (guardados..itens)
        .map(|numero| &preparados[numero * PASSO_DE_EMBARALHAR % preparados.len()]);
    biblioteca.registrar(ordem, "galeria")?;
    Ok(())
}

fn preparar(pasta: &Path) -> Result<Vec<Preparado>, Erro> {
    let entrada = pasta.join("amostra");
    fs::create_dir_all(&entrada).map_err(|causa| Erro::Arquivo {
        caminho: entrada.clone(),
        causa,
    })?;
    let proxima = AtomicUsize::new(0);
    let linhas = thread::available_parallelism().map_or(4, usize::from);
    let partes: Vec<Result<Vec<Preparado>, Erro>> = thread::scope(|escopo| {
        let tarefas: Vec<_> = (0..linhas)
            .map(|_| escopo.spawn(|| preparar_parte(pasta, &entrada, &proxima)))
            .collect();
        tarefas
            .into_iter()
            .map(|tarefa| tarefa.join().expect("desenhar a amostra não falha"))
            .collect()
    });
    let mut preparados = Vec::with_capacity(DISTINTAS);
    for parte in partes {
        preparados.extend(parte?);
    }
    Ok(preparados)
}

fn preparar_parte(
    pasta: &Path,
    entrada: &Path,
    proxima: &AtomicUsize,
) -> Result<Vec<Preparado>, Erro> {
    let mut preparados = Vec::new();
    loop {
        let numero = proxima.fetch_add(1, Ordering::Relaxed);
        if numero >= DISTINTAS {
            return Ok(preparados);
        }
        let caminho = entrada.join(format!("{numero:04}.jpg"));
        desenhar(numero)
            .save(&caminho)
            .map_err(|causa| Erro::Arquivo {
                caminho: caminho.clone(),
                causa: std::io::Error::other(causa),
            })?;
        preparados.push(Biblioteca::preparar(pasta, &caminho)?);
        fs::remove_file(&caminho).map_err(|causa| Erro::Arquivo { caminho, causa })?;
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
