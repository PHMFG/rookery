use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{Autor, Efeito, Problema, Volta, consertar, dia_escrito};
use serde_json::{Value, json};

use crate::AUTOR;
use crate::problemas::{agrupar, em_json, escrever};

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
    let conserto = consertar(
        &pedido.biblioteca()?,
        Autor::manutencao(AUTOR),
        efeito,
        &pedido.progresso("Consertando"),
    )?;
    let com_conserto = agrupar(
        conserto
            .exame
            .problemas
            .iter()
            .filter(|problema| problema.tem_conserto()),
    );
    let perdidos = agrupar(conserto.exame.problemas.iter().filter(|problema| {
        matches!(
            problema,
            Problema::OriginalSumiu { .. } | Problema::OriginalAlterado { .. }
        )
    }));
    let dados = json!({
        "applied": efeito == Efeito::Gravar && !com_conserto.is_empty(),
        "backup": conserto.copia,
        "restored": conserto.volta.as_ref().map_or(Ok(Value::Null), volta_em_json)?,
        "changes": em_json(&com_conserto),
        "lost": em_json(&perdidos),
        "thumbnails_backup": conserto.miniaturas_de_lado,
        "orphan_thumbnails": conserto.miniaturas_salvas.as_ref().map(|salvas| json!({
            "path": salvas.pasta,
            "count": salvas.quantas,
        })),
        "skipped": conserto.ficaram,
    });
    let mut partes = Vec::new();
    if com_conserto.is_empty() {
        partes.push("Nada para consertar.".to_owned());
    } else {
        let titulo = match efeito {
            Efeito::Simular => "O conserto faria isto:",
            Efeito::Gravar => "Consertado:",
        };
        partes.push(format!("{titulo}\n\n{}", escrever(&com_conserto)));
    }
    if let Some(volta) = &conserto.volta {
        partes.push(escrever_volta(volta, efeito)?);
    }
    if let Some(copia) = &conserto.copia {
        partes.push(format!("O banco de antes está em {}", copia.display()));
    }
    if let Some(miniaturas) = &conserto.miniaturas_de_lado {
        partes.push(format!(
            "As miniaturas danificadas ficaram guardadas, porque pode faltar o original de alguma foto:\n  {}",
            miniaturas.display()
        ));
    }
    if let Some(salvas) = &conserto.miniaturas_salvas {
        partes.push(format!(
            "{}, porque pode ser a única imagem de uma foto:\n  {}",
            contar(
                salvas.quantas,
                "miniatura sem original ficou guardada",
                "miniaturas sem original ficaram guardadas"
            ),
            salvas.pasta.display()
        ));
    }
    if !perdidos.is_empty() {
        partes.push(format!(
            "Sem volta sem uma cópia:\n\n{}\n\nSe você tem uma: rookery restore <cópia>",
            escrever(&perdidos)
        ));
    }
    if !conserto.ficaram.is_empty() {
        let caminhos: Vec<String> = conserto
            .ficaram
            .iter()
            .map(|caminho| caminho.display().to_string())
            .collect();
        partes.push(format!(
            "Não consegui ler ou tirar, e ficou onde estava:\n\n{}\n\nVeja a permissão desses arquivos e rode de novo",
            caminhos.join("\n")
        ));
    }
    let resposta = Resposta::certa(dados, partes.join("\n\n"));
    Ok(if perdidos.is_empty() && conserto.ficaram.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}

fn volta_em_json(volta: &Volta) -> Result<Value, Falha> {
    Ok(match volta {
        Volta::Copia(copia) => json!({
            "from": "copy",
            "path": copia.caminho,
            "date": dia_escrito(copia.feita_em)?,
            "items": copia.itens,
        }),
        Volta::CopiaVazia(caminho) => json!({ "from": "empty_copy", "path": caminho }),
        Volta::BancoNovo => json!({ "from": "nothing" }),
    })
}

fn escrever_volta(volta: &Volta, efeito: Efeito) -> Result<String, Falha> {
    let nada_volta = "pastas, etiquetas e nomes não voltam. Os arquivos que ainda estão na \
                      biblioteca entram na pasta Recuperados";
    Ok(match volta {
        Volta::Copia(copia) => format!(
            "O banco {} à cópia de {}, com {}:\n  {}",
            match efeito {
                Efeito::Simular => "voltaria",
                Efeito::Gravar => "voltou",
            },
            dia_escrito(copia.feita_em)?,
            contar(copia.itens, "item", "itens"),
            copia.caminho.display(),
        ),
        Volta::CopiaVazia(_) => format!("Todas as cópias estão vazias: {nada_volta}"),
        Volta::BancoNovo => format!("Não há cópia que dê para abrir: {nada_volta}"),
    })
}
