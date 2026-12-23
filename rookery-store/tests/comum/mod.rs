#![allow(dead_code, reason = "cada arquivo de teste usa uma parte")]

use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use rookery_store::{Autor, Biblioteca, ItemId};
use tempfile::TempDir;

pub fn pasta() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

pub fn abrir(pasta: &Path) -> Biblioteca {
    abrir_como(pasta, Autor::tela("teste"))
}

pub fn abrir_como(pasta: &Path, autor: Autor) -> Biblioteca {
    Biblioteca::abrir_ou_criar(pasta, autor).expect("a biblioteca abre")
}

pub fn imagem(pasta: &Path, nome: &str, cor: [u8; 3]) -> PathBuf {
    let caminho = pasta.join(nome);
    RgbImage::from_pixel(800, 400, Rgb(cor))
        .save(&caminho)
        .expect("a imagem de teste é gravada");
    caminho
}

pub fn texto(pasta: &Path, nome: &str, conteudo: &str) -> PathBuf {
    let caminho = pasta.join(nome);
    fs::write(&caminho, conteudo).expect("o arquivo de teste é gravado");
    caminho
}

pub fn guardar_texto(biblioteca: &mut Biblioteca, nome: &str, conteudo: &str) -> ItemId {
    let fora = pasta();
    let origem = texto(fora.path(), nome, conteudo);
    biblioteca
        .guardar(&origem)
        .expect("o arquivo de teste entra")
        .item()
}

pub fn arquivos(pasta: &Path) -> Vec<PathBuf> {
    let Ok(entradas) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    entradas
        .map(|entrada| entrada.expect("a pasta pode ser lida").path())
        .flat_map(|caminho| {
            if caminho.is_dir() {
                arquivos(&caminho)
            } else {
                vec![caminho]
            }
        })
        .collect()
}
