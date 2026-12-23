use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta};
use rookery_store::{Autor, Efeito, Problema, consertar};
use serde_json::json;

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
        "changes": em_json(&com_conserto),
        "lost": em_json(&perdidos),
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
    if let Some(copia) = &conserto.copia {
        partes.push(format!("O banco de antes está em {}", copia.display()));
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
