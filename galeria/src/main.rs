#![doc = include_str!("../../docs/publica/galeria.md")]

mod amostra;
mod estante;
mod janela;
mod medicao;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use rookery_store::Erro;

const USO: &str = "uso: galeria [--medir | --so-criar] [--escuro] [--itens N] [--pasta CAMINHO]";
const ITENS: usize = 100_000;

pub(crate) struct Pedido {
    pub pasta: PathBuf,
    pub itens: usize,
    pub medir: bool,
    pub so_criar: bool,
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

fn mostrar(pedido: Pedido, abertura: Instant) -> Result<(), Erro> {
    amostra::criar_se_faltar(&pedido.pasta, pedido.itens)?;
    if pedido.so_criar {
        return Ok(());
    }
    janela::abrir(pedido, abertura);
    Ok(())
}

fn ler(mut argumentos: impl Iterator<Item = String>) -> Option<Pedido> {
    let mut pedido = Pedido {
        pasta: std::env::temp_dir().join("rookery-galeria/biblioteca"),
        itens: ITENS,
        medir: false,
        so_criar: false,
        escuro: false,
    };
    while let Some(argumento) = argumentos.next() {
        match argumento.as_str() {
            "--medir" => pedido.medir = true,
            "--so-criar" => pedido.so_criar = true,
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
    use super::*;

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
    fn argumento_desconhecido_mostra_o_uso() {
        assert!(ler(textos("--medri")).is_none());
        assert!(ler(textos("--itens muitos")).is_none());
    }
}
