use std::path::PathBuf;

use rookery_cli::{
    Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar, escrever_bytes,
};
use rookery_store::{Efeito, restaurar};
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
    let copiado = restaurar(
        &pedido.biblioteca()?,
        &copia,
        efeito,
        &pedido.progresso("Restaurando"),
    )?;
    let verbo = match efeito {
        Efeito::Gravar => "Voltei",
        Efeito::Simular => "Voltaria",
    };
    let avisos = avisar(&copiado);
    let resposta = Resposta::certa(
        json!({
            "applied": efeito == Efeito::Gravar,
            "path": copia,
            "files": copiado.originais,
            "bytes": copiado.bytes,
            "missing": copiado.faltando,
            "altered": copiado.alterados,
        }),
        format!(
            "{verbo} à cópia {}, com {} ({}) que a biblioteca não tinha.{avisos}\nConfira com `rookery check`",
            copia.display(),
            contar(copiado.originais, "arquivo", "arquivos"),
            escrever_bytes(copiado.bytes),
        ),
    );
    Ok(if avisos.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}
