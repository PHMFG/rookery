use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argumento, Codigo, Comando, Falha, Pedido, Programa, Resposta, contar};
use rookery_search::ler;
use rookery_store::{Biblioteca, Erro, Ficha, ItemId, Leitor};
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

pub fn achados(biblioteca: &Path, escrito: &str) -> Result<Vec<Ficha>, Falha> {
    let leitor = Leitor::abrir(biblioteca)?;
    let escrito = ler(escrito, &leitor.pastas()?)?;
    if let Some(aviso) = escrito.avisos.first() {
        let mensagem = format!("não entendi {}", aviso.escrito);
        return Err(Falha::nova(Codigo::UsoErrado, mensagem, aviso.dica));
    }
    leitor
        .procurar(&escrito.com_palavras())?
        .into_iter()
        .map(|entrada| Ok(leitor.ficha(leitor.identificador(entrada.ordem)?)?))
        .collect()
}

pub fn lembrar_escolhidos(biblioteca: &mut Biblioteca, itens: &[ItemId]) -> Result<(), Erro> {
    biblioteca.guardar_dado(SELECAO, json!(itens).to_string().as_bytes())
}

pub fn escolhidos(biblioteca: &Path) -> Result<Vec<Ficha>, Falha> {
    let leitor = Leitor::abrir(biblioteca)?;
    let guardados = leitor.dado(APP, SELECAO)?.unwrap_or_default();
    let itens: Vec<ItemId> = serde_json::from_slice(&guardados).unwrap_or_default();
    itens
        .into_iter()
        .map(|item| leitor.ficha(item))
        .filter(|ficha| !matches!(ficha, Err(Erro::ItemInexistente)))
        .map(|ficha| Ok(ficha?))
        .collect()
}

pub fn em_json(ficha: &Ficha) -> Value {
    json!({
        "id": ficha.id,
        "name": ficha.nome,
        "tags": ficha.etiquetas,
        "rating": ficha.avaliacao.estrelas(),
        "path": ficha.original,
    })
}

fn responder(fichas: &[Ficha]) -> Resposta {
    let itens: Vec<Value> = fichas.iter().map(em_json).collect();
    let mut linhas = vec![contar(fichas.len(), "item", "itens")];
    linhas.extend(fichas.iter().map(|ficha| ficha.nome.clone()));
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
