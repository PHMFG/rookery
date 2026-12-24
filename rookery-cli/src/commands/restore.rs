use std::path::PathBuf;

use rookery_cli::{
    Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar, escrever_bytes,
};
use rookery_store::{Effect, restore};
use serde_json::json;

use super::backup::avisar;

pub(crate) const RESTORE: Comando = Comando {
    nome: "restore",
    resumo: "Volta a biblioteca a uma cópia. O banco atual é guardado antes, e nenhum arquivo é apagado",
    argumentos: &[Argumento {
        nome: "cópia",
        obrigatorio: true,
        resumo: "A pasta feita pelo backup, ou um banco da pasta copias",
    }],
    opcoes: &[Opcao::SIMULAR],
    exemplos: &[
        "rookery restore /Volumes/Disco/copia-de-dezembro --dry-run",
        "rookery restore ~/Biblioteca/copias/dia-2026-12-21.db",
    ],
    fazer: voltar,
};

fn voltar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let copia = PathBuf::from(pedido.argumento(0).unwrap_or_default());
    let efeito = pedido.efeito();
    let copiado = restore(
        &pedido.biblioteca()?,
        &copia,
        efeito,
        &pedido.progresso("Restaurando"),
    )?;
    let verbo = match efeito {
        Effect::Apply => "Voltei",
        Effect::DryRun => "Voltaria",
    };
    let avisos = avisar(&copiado);
    let resposta = Resposta::certa(
        json!({
            "applied": efeito == Effect::Apply,
            "path": copia,
            "files": copiado.originals,
            "bytes": copiado.bytes,
            "missing": copiado.missing,
            "altered": copiado.altered,
        }),
        format!(
            "{verbo} à cópia {}, com {} ({}) que a biblioteca não tinha.{avisos}\nConfira com `rookery check`",
            copia.display(),
            contar(copiado.originals, "arquivo", "arquivos"),
            escrever_bytes(copiado.bytes),
        ),
    );
    Ok(if avisos.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}
