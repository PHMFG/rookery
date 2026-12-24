use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{Author, Effect, Problem, Recovery, format_day, repair};
use serde_json::{Value, json};

use crate::AUTOR;
use crate::problems::{agrupar, em_json, escrever};

pub(crate) const REPAIR: Comando = Comando {
    nome: "repair",
    resumo: "Conserta o que a conferência achou, com uma cópia do banco antes. Pede os apps fechados",
    argumentos: &[],
    opcoes: &[Opcao::SIMULAR],
    exemplos: &["rookery repair --dry-run", "rookery repair"],
    fazer: reparar,
};

fn reparar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let efeito = pedido.efeito();
    let conserto = repair(
        &pedido.biblioteca()?,
        Author::maintenance(AUTOR),
        efeito,
        &pedido.progresso("Consertando"),
    )?;
    let com_conserto = agrupar(
        conserto
            .check
            .problems
            .iter()
            .filter(|problema| problema.is_repairable()),
    );
    let perdidos = agrupar(conserto.check.problems.iter().filter(|problema| {
        matches!(
            problema,
            Problem::MissingOriginal { .. } | Problem::AlteredOriginal { .. }
        )
    }));
    let dados = json!({
        "applied": efeito == Effect::Apply && !com_conserto.is_empty(),
        "backup": conserto.backup,
        "restored": conserto.recovery.as_ref().map_or(Ok(Value::Null), volta_em_json)?,
        "changes": em_json(&com_conserto),
        "lost": em_json(&perdidos),
        "thumbnails_backup": conserto.set_aside_thumbnails,
        "orphan_thumbnails": conserto.rescued_thumbnails.as_ref().map(|salvas| json!({
            "path": salvas.folder,
            "count": salvas.count,
        })),
        "skipped": conserto.remaining,
    });
    let mut partes = Vec::new();
    if com_conserto.is_empty() {
        partes.push("Nada para consertar.".to_owned());
    } else {
        let titulo = match efeito {
            Effect::DryRun => "O conserto faria isto:",
            Effect::Apply => "Consertado:",
        };
        partes.push(format!("{titulo}\n\n{}", escrever(&com_conserto)));
    }
    if let Some(volta) = &conserto.recovery {
        partes.push(escrever_volta(volta, efeito)?);
    }
    if let Some(copia) = &conserto.backup {
        partes.push(format!("O banco de antes está em {}", copia.display()));
    }
    if let Some(miniaturas) = &conserto.set_aside_thumbnails {
        partes.push(format!(
            "As miniaturas danificadas ficaram guardadas, porque pode faltar o original de alguma foto:\n  {}",
            miniaturas.display()
        ));
    }
    if let Some(salvas) = &conserto.rescued_thumbnails {
        partes.push(format!(
            "{}, porque pode ser a única imagem de uma foto:\n  {}",
            contar(
                salvas.count,
                "miniatura sem original ficou guardada",
                "miniaturas sem original ficaram guardadas"
            ),
            salvas.folder.display()
        ));
    }
    if !perdidos.is_empty() {
        partes.push(format!(
            "Sem volta sem uma cópia:\n\n{}\n\nSe você tem uma: rookery restore <cópia>",
            escrever(&perdidos)
        ));
    }
    if !conserto.remaining.is_empty() {
        let caminhos: Vec<String> = conserto
            .remaining
            .iter()
            .map(|caminho| caminho.display().to_string())
            .collect();
        partes.push(format!(
            "Não consegui ler ou tirar, e ficou onde estava:\n\n{}\n\nVeja a permissão desses arquivos e rode de novo",
            caminhos.join("\n")
        ));
    }
    let resposta = Resposta::certa(dados, partes.join("\n\n"));
    Ok(if perdidos.is_empty() && conserto.remaining.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}

fn volta_em_json(volta: &Recovery) -> Result<Value, Falha> {
    Ok(match volta {
        Recovery::CopyOutcome(copia) => json!({
            "from": "copy",
            "path": copia.path,
            "date": format_day(copia.created_at)?,
            "items": copia.items,
        }),
        Recovery::EmptyBackup(caminho) => json!({ "from": "empty_copy", "path": caminho }),
        Recovery::NewDatabase => json!({ "from": "nothing" }),
    })
}

fn escrever_volta(volta: &Recovery, efeito: Effect) -> Result<String, Falha> {
    let nada_volta = "pastas, etiquetas e nomes não voltam. Os arquivos que ainda estão na \
                      biblioteca entram na pasta Recuperados";
    Ok(match volta {
        Recovery::CopyOutcome(copia) => format!(
            "O banco {} à cópia de {}, com {}:\n  {}",
            match efeito {
                Effect::DryRun => "voltaria",
                Effect::Apply => "voltou",
            },
            format_day(copia.created_at)?,
            contar(copia.items, "item", "itens"),
            copia.path.display(),
        ),
        Recovery::EmptyBackup(_) => format!("Todas as cópias estão vazias: {nada_volta}"),
        Recovery::NewDatabase => format!("Não há cópia que dê para abrir: {nada_volta}"),
    })
}
