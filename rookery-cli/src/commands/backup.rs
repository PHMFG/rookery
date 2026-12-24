use std::path::PathBuf;

use rookery_cli::{
    Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar, escrever_bytes,
};
use rookery_store::{Author, CopySummary, Effect, Library};
use serde_json::json;

use crate::AUTOR;

pub(crate) const BACKUP: Comando = Comando {
    nome: "backup",
    resumo: "Copia a biblioteca inteira para outra pasta. Funciona com os apps abertos",
    argumentos: &[Argumento {
        nome: "destino",
        obrigatorio: true,
        resumo: "Uma pasta vazia ou que ainda não existe",
    }],
    opcoes: &[Opcao::SIMULAR],
    exemplos: &["rookery backup /Volumes/Disco/copia-de-dezembro"],
    fazer: copiar,
};

fn copiar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let destino = PathBuf::from(pedido.argumento(0).unwrap_or_default());
    let efeito = pedido.efeito();
    let biblioteca =
        Library::open(pedido.biblioteca()?, Author::maintenance(AUTOR))?.with_effect(efeito);
    let copiado = biblioteca.back_up_to(&destino, &pedido.progresso("Copiando"))?;
    let verbo = match efeito {
        Effect::Apply => "Copiei",
        Effect::DryRun => "Copiaria",
    };
    let avisos = avisar(&copiado);
    let resposta = Resposta::certa(
        json!({
            "applied": efeito == Effect::Apply,
            "path": destino,
            "files": copiado.originals,
            "bytes": copiado.bytes,
            "missing": copiado.missing,
            "altered": copiado.altered,
        }),
        format!(
            "{verbo} o banco e {} ({}) para {}{avisos}",
            contar(copiado.originals, "arquivo", "arquivos"),
            escrever_bytes(copiado.bytes),
            destino.display()
        ),
    );
    Ok(if avisos.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}

pub(crate) fn avisar(copiado: &CopySummary) -> String {
    let avisos = [
        (
            copiado.missing,
            "arquivo já não estava",
            "arquivos já não estavam",
        ),
        (
            copiado.altered,
            "arquivo estava alterado",
            "arquivos estavam alterados",
        ),
    ];
    avisos
        .into_iter()
        .filter(|(quantos, ..)| *quantos > 0)
        .map(|(quantos, um, varios)| {
            format!(
                "\n{} no lugar de origem. Veja com `rookery check`",
                contar(quantos, um, varios)
            )
        })
        .collect()
}
