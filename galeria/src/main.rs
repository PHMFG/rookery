#![doc = include_str!("../../docs/public/galeria.md")]

mod components;
mod image_page;
mod measurement;
mod motions;
mod shelf;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use rookery_cli::criar_amostra;
use rookery_store::{Author, Error, Library};
use window::Vista;

const USO: &str = "uso: galeria [--medir | --so-criar | --pecas | --movimentos | --imagem] [--escuro] [--itens N] [--pasta CAMINHO]";
const NOME: &str = "galeria";
const ITENS: usize = 100_000;

pub(crate) struct Pedido {
    pub pasta: PathBuf,
    pub itens: usize,
    pub medir: bool,
    pub so_criar: bool,
    pub vista: Vista,
    pub escuro: bool,
}

fn main() -> ExitCode {
    let abertura = Instant::now();
    let Some(pedido) = ler(std::env::args().skip(1)) else {
        eprintln!("{USO}");
        return ExitCode::from(2);
    };
    match mostrar(pedido, abertura) {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::FAILURE
        }
    }
}

fn mostrar(pedido: Pedido, abertura: Instant) -> Result<(), Error> {
    preparar(&pedido)?;
    if pedido.so_criar {
        return Ok(());
    }
    window::abrir(pedido, abertura);
    Ok(())
}

fn preparar(pedido: &Pedido) -> Result<(), Error> {
    let autor = Author::screen(NOME);
    let pronta = Library::open(&pedido.pasta, autor.clone())
        .and_then(|biblioteca| biblioteca.reader()?.total())
        .is_ok_and(|guardados| guardados >= pedido.itens);
    if !pronta {
        criar_amostra(&pedido.pasta, autor, pedido.itens, &|_, _| {})?;
    }
    Ok(())
}

fn ler(mut argumentos: impl Iterator<Item = String>) -> Option<Pedido> {
    let mut pedido = Pedido {
        pasta: std::env::temp_dir().join("rookery-galeria/biblioteca"),
        itens: ITENS,
        medir: false,
        so_criar: false,
        vista: Vista::Mosaico,
        escuro: false,
    };
    while let Some(argumento) = argumentos.next() {
        match argumento.as_str() {
            "--medir" => pedido.medir = true,
            "--so-criar" => pedido.so_criar = true,
            "--pecas" => pedido.vista = Vista::Pecas,
            "--movimentos" => pedido.vista = Vista::Movimentos,
            "--imagem" => pedido.vista = Vista::Imagem,
            "--escuro" => pedido.escuro = true,
            "--itens" => pedido.itens = argumentos.next()?.parse().ok()?,
            "--pasta" => pedido.pasta = argumentos.next()?.into(),
            _ => return None,
        }
    }
    Some(pedido)
}

#[cfg(test)]
mod testes {
    use std::collections::BTreeSet;

    use rookery_ui::TileSource;

    use super::*;
    use crate::motions::photos::Aves;

    fn textos(texto: &str) -> impl Iterator<Item = String> {
        texto.split_whitespace().map(String::from)
    }

    #[test]
    fn sem_argumento_abre_cem_mil_itens() {
        let pedido = ler(textos("")).unwrap();
        assert_eq!((pedido.itens, pedido.medir), (100_000, false));
    }

    #[test]
    fn a_biblioteca_de_teste_fica_fora_das_pastas_protegidas() {
        let pedido = ler(textos("")).unwrap();
        assert!(pedido.pasta.starts_with(std::env::temp_dir()));
    }

    #[test]
    fn as_fotos_abrem_e_o_quadro_tem_a_forma_delas() {
        let aves = Aves::novas(0..18);
        let nomes: BTreeSet<String> = (0..aves.total()).map(|foto| aves.name(foto)).collect();
        assert_eq!(nomes.len(), aves.total());
        for foto in 0..aves.total() {
            let pontos = image::load_from_memory(&aves.thumbnail(foto).unwrap()).unwrap();
            assert!(pontos.width() >= 480, "{}", aves.name(foto));
            let forma = pontos.height() as f32 / pontos.width() as f32;
            assert_eq!(aves.tile(foto).height, forma, "{}", aves.name(foto));
        }
    }

    #[test]
    fn os_trinta_e_dois_movimentos_do_livro_estao_na_galeria() {
        let livro = include_str!("../../docs/DESIGN.md");
        let (_, movimentos) = livro.split_once("### Gesto: varrer").unwrap();
        let (movimentos, _) = movimentos.split_once("### Regras").unwrap();
        let do_livro: BTreeSet<&str> = movimentos
            .lines()
            .filter_map(|linha| linha.strip_prefix("**")?.split_once(".**"))
            .map(|(nome, _)| nome)
            .collect();
        let da_galeria: BTreeSet<&str> = motions::CENAS.iter().map(|cena| cena.nome).collect();
        assert_eq!(do_livro.len(), 32);
        assert_eq!(da_galeria, do_livro);
    }

    #[test]
    fn argumento_desconhecido_mostra_o_uso() {
        assert!(ler(textos("--medri")).is_none());
        assert!(ler(textos("--itens muitos")).is_none());
    }
}
