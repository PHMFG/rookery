use rookery_cli::{Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{Author, Effect, Library, ThumbnailScope};
use serde_json::json;

use crate::AUTOR;

pub(crate) const REBUILD: Comando = Comando {
    nome: "rebuild",
    resumo: "Refaz as miniaturas e o índice da pesquisa a partir dos arquivos",
    argumentos: &[Argumento {
        nome: "parte",
        obrigatorio: false,
        resumo: "thumbnails ou index. Sem nada, refaz os dois",
    }],
    opcoes: &[Opcao::SIMULAR],
    exemplos: &["rookery rebuild", "rookery rebuild index"],
    fazer: refazer,
};

fn refazer(pedido: &Pedido) -> Result<Resposta, Falha> {
    let (miniaturas, indice) = match pedido.argumento(0) {
        None => (true, true),
        Some("thumbnails") => (true, false),
        Some("index") => (false, true),
        Some(outra) => {
            return Err(Falha::nova(
                Codigo::UsoErrado,
                format!("não sei refazer \"{outra}\""),
                "use thumbnails, index ou nada, para os dois",
            ));
        }
    };
    let efeito = pedido.efeito();
    let mut biblioteca =
        Library::open(pedido.biblioteca()?, Author::maintenance(AUTOR))?.with_effect(efeito);
    let miniaturas = miniaturas
        .then(|| {
            biblioteca.rebuild_thumbnails(
                ThumbnailScope::All,
                &pedido.progresso("Refazendo miniaturas"),
            )
        })
        .transpose()?;
    let indice = indice
        .then(|| biblioteca.rebuild_text_index())
        .transpose()?;
    let feito: Vec<String> = [
        miniaturas.map(|quantas| contar(quantas, "miniatura", "miniaturas")),
        indice.map(|quantos| format!("o índice de {}", contar(quantos, "item", "itens"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let verbo = match efeito {
        Effect::Apply => "Refiz",
        Effect::DryRun => "Refaria",
    };
    Ok(Resposta::certa(
        json!({
            "applied": efeito == Effect::Apply,
            "thumbnails": miniaturas,
            "indexed_items": indice,
        }),
        format!("{verbo} {}.", feito.join(" e ")),
    ))
}
