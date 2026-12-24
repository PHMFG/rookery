use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rookery_indexer::Cliente;
use rookery_search::{Modo, Pesquisa, ler, pesquisar, por_em_dia};
use rookery_store::{Author, Library};

const MOSTRAR: usize = 5;

fn main() -> Result<(), Box<dyn Error>> {
    let mut argumentos = std::env::args().skip(1);
    let ajuda = "use: procurar PASTA_DO_MODELO PASTA_DE_ARQUIVOS FRASES";
    let modelo = PathBuf::from(argumentos.next().ok_or(ajuda)?);
    let arquivos = PathBuf::from(argumentos.next().ok_or(ajuda)?);
    let pasta = tempfile::tempdir()?;
    let biblioteca = pasta.path().canonicalize()?.join("biblioteca");
    let indice = Cliente::novo(&biblioteca, modelo).com_programa(programa());
    let mut biblioteca = Library::open_or_create(&biblioteca, Author::terminal("procurar"))?;
    for arquivo in fs::read_dir(arquivos)? {
        biblioteca.add(&arquivo?.path())?;
    }
    let leitor = biblioteca.reader()?;
    por_em_dia(&leitor, &indice, None)?;
    while indice.situacao()?.na_fila > 0 {
        thread::sleep(Duration::from_millis(50));
    }
    println!("{:?}", indice.situacao()?);
    let pesquisa = Pesquisa {
        modo: Modo::Significado,
        parecido: 0.0,
        ..Pesquisa::default()
    };
    for frase in argumentos {
        let resultado = pesquisar(&leitor, &indice, &ler(&frase, &[])?, &pesquisa)?;
        println!("{frase}");
        for achado in resultado.achados.iter().take(MOSTRAR) {
            let ficha = leitor.details(leitor.item_id(achado.entrada.sequence)?)?;
            println!(
                "    {:.3}  {}",
                achado.semelhanca.unwrap_or(0.0),
                ficha.name
            );
        }
    }
    Ok(())
}

fn programa() -> PathBuf {
    std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(|pasta| pasta.join("rookery-indexer"))
        .unwrap_or_default()
}
