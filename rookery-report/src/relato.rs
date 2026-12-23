use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

const RELATOS_GUARDADOS: usize = 10;
const FIM_DO_NOME: &str = ".json";

static QUEDAS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identidade {
    pub app: String,
    pub versao: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relato {
    pub app: String,
    pub versao: String,
    pub em: i64,
    pub arquivo: String,
    pub linha: u32,
    pub funcoes: Vec<String>,
}

pub fn pasta_do_usuario() -> Option<PathBuf> {
    env::home_dir().map(|casa| casa.join("Library/Application Support/Rookery/quedas"))
}

pub fn ler(pasta: &Path) -> Vec<Relato> {
    let mut relatos: Vec<Relato> = arquivos(pasta)
        .iter()
        .filter_map(|caminho| fs::read(caminho).ok())
        .filter_map(|escrito| serde_json::from_slice(&escrito).ok())
        .collect();
    relatos.sort_by_key(|relato| std::cmp::Reverse(relato.em));
    relatos
}

pub(crate) fn guardar(pasta: &Path, relato: &Relato) -> io::Result<()> {
    fs::create_dir_all(pasta)?;
    let nome = format!(
        "{:015}-{}-{:03}{FIM_DO_NOME}",
        relato.em,
        std::process::id(),
        QUEDAS.fetch_add(1, Ordering::Relaxed)
    );
    fs::write(pasta.join(nome), serde_json::to_vec_pretty(relato)?)?;
    let mut antigos = arquivos(pasta);
    antigos.sort();
    let sobram = antigos.len().saturating_sub(RELATOS_GUARDADOS);
    antigos.iter().take(sobram).try_for_each(fs::remove_file)
}

fn arquivos(pasta: &Path) -> Vec<PathBuf> {
    fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entrada| entrada.path())
        .filter(|caminho| caminho.to_string_lossy().ends_with(FIM_DO_NOME))
        .collect()
}
