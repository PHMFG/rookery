use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argumento, Codigo, Comando, Falha, Pedido, Programa, Resposta, contar};
use rookery_search::parse;
use rookery_store::{Error, ItemDetails, ItemId, Library, Reader};
use serde_json::{Value, json};

const APP: &str = "estante";
const SELECAO: &str = "selecao";

const PROCURAR: Comando = Comando {
    nome: "search",
    resumo: "Procura por palavras e filtros",
    argumentos: &[Argumento {
        nome: "busca",
        obrigatorio: true,
        resumo: "Palavras e filtros, entre aspas",
    }],
    opcoes: &[],
    exemplos: &["estante search \"gato tipo:imagem\""],
    fazer: procurar,
};

const ESCOLHIDOS: Comando = Comando {
    nome: "selected",
    resumo: "Mostra o que está escolhido na janela do app",
    argumentos: &[],
    opcoes: &[],
    exemplos: &["estante selected --json"],
    fazer: mostrar_escolhidos,
};

fn procurar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let escrito = pedido.argumento(0).unwrap_or_default();
    Ok(responder(&achados(&pedido.biblioteca()?, escrito)?))
}

fn mostrar_escolhidos(pedido: &Pedido) -> Result<Resposta, Falha> {
    Ok(responder(&escolhidos(&pedido.biblioteca()?)?))
}

pub fn achados(biblioteca: &Path, escrito: &str) -> Result<Vec<ItemDetails>, Falha> {
    let leitor = Reader::open(biblioteca)?;
    let escrito = parse(escrito, &leitor.folders()?)?;
    if let Some(aviso) = escrito.notices.first() {
        let mensagem = format!("não entendi {}", aviso.source);
        return Err(Falha::nova(Codigo::UsoErrado, mensagem, aviso.hint));
    }
    leitor
        .find(&escrito.with_words())?
        .into_iter()
        .map(|entrada| Ok(leitor.details(leitor.item_id(entrada.sequence)?)?))
        .collect()
}

pub fn lembrar_escolhidos(biblioteca: &mut Library, itens: &[ItemId]) -> Result<(), Error> {
    biblioteca.set_data(SELECAO, json!(itens).to_string().as_bytes())
}

pub fn escolhidos(biblioteca: &Path) -> Result<Vec<ItemDetails>, Falha> {
    let leitor = Reader::open(biblioteca)?;
    let guardados = leitor.data(APP, SELECAO)?.unwrap_or_default();
    let itens: Vec<ItemId> = serde_json::from_slice(&guardados).unwrap_or_default();
    itens
        .into_iter()
        .map(|item| leitor.details(item))
        .filter(|ficha| !matches!(ficha, Err(Error::ItemNotFound)))
        .map(|ficha| Ok(ficha?))
        .collect()
}

pub fn em_json(ficha: &ItemDetails) -> Value {
    json!({
        "id": ficha.id,
        "name": ficha.name,
        "tags": ficha.tags,
        "rating": ficha.rating.stars(),
        "path": ficha.original,
    })
}

fn responder(fichas: &[ItemDetails]) -> Resposta {
    let itens: Vec<Value> = fichas.iter().map(em_json).collect();
    let mut linhas = vec![contar(fichas.len(), "item", "itens")];
    linhas.extend(fichas.iter().map(|ficha| ficha.name.clone()));
    Resposta::certa(json!({ "items": itens }), linhas.join("\n"))
}

fn main() -> ExitCode {
    let programa = Programa {
        nome: APP,
        versao: env!("CARGO_PKG_VERSION"),
        resumo: "Procura na biblioteca.",
        comandos: &[PROCURAR, ESCOLHIDOS],
    };
    programa.rodar(std::env::args().skip(1))
}
