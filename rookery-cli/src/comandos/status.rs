use rookery_cli::{
    Comando, Falha, Pedido, Resposta, contar, escrever_bytes, escrever_numero, tabela,
};
use rookery_store::{Leitor, Resumo, Visita, dia_escrito, em_uso};
use serde_json::json;

pub(crate) const STATUS: Comando = Comando {
    nome: "status",
    resumo: "Mostra onde está a biblioteca, o tamanho, a versão e quais apps conseguem abrir",
    argumentos: &[],
    opcoes: &[],
    exemplos: &["rookery status", "rookery status --json"],
    fazer: situar,
};

fn situar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let pasta = pedido.biblioteca()?;
    let aberta = em_uso(&pasta);
    let leitor = Leitor::abrir(&pasta)?;
    let resumo = leitor.resumo()?;
    let dados = json!({
        "path": leitor.pasta(),
        "id": leitor.id()?,
        "in_use": aberta,
        "format": { "current": resumo.formato.atual, "minimum": resumo.formato.minimo },
        "items": resumo.itens,
        "in_trash": resumo.na_lixeira,
        "folders": resumo.pastas,
        "tags": resumo.etiquetas,
        "files": resumo.originais,
        "bytes": resumo.bytes,
        "database_bytes": resumo.bytes_do_banco,
        "thumbnail_bytes": resumo.bytes_das_miniaturas,
        "apps": resumo.apps.iter().map(app_em_json).collect::<Vec<_>>(),
    });
    let texto = format!(
        "Biblioteca em {}\n\n{}{}",
        leitor.pasta().display(),
        tabela(&linhas(&resumo, aberta)),
        apps(&resumo.apps),
    );
    Ok(Resposta::certa(dados, texto))
}

fn linhas(resumo: &Resumo, aberta: bool) -> [(&'static str, String); 6] {
    [
        (
            "Itens",
            format!(
                "{}, mais {} na lixeira",
                escrever_numero(resumo.itens),
                escrever_numero(resumo.na_lixeira)
            ),
        ),
        (
            "Arquivos",
            format!(
                "{}, {}",
                escrever_numero(resumo.originais),
                escrever_bytes(resumo.bytes)
            ),
        ),
        (
            "Organização",
            format!(
                "{} e {}",
                contar(resumo.pastas, "pasta", "pastas"),
                contar(resumo.etiquetas, "etiqueta", "etiquetas")
            ),
        ),
        (
            "Banco",
            format!(
                "{}, mais {} de miniaturas",
                escrever_bytes(resumo.bytes_do_banco),
                escrever_bytes(resumo.bytes_das_miniaturas)
            ),
        ),
        (
            "Formato",
            format!(
                "versão {}, abre em apps a partir da {}",
                resumo.formato.atual, resumo.formato.minimo
            ),
        ),
        (
            "Em uso agora",
            if aberta { "sim" } else { "não" }.to_owned(),
        ),
    ]
}

fn apps(visitas: &[Visita]) -> String {
    if visitas.is_empty() {
        return String::new();
    }
    let linhas: Vec<(&str, String)> = visitas
        .iter()
        .map(|visita| {
            let abre = if visita.consegue_abrir {
                "consegue abrir"
            } else {
                "precisa ser atualizado"
            };
            (
                visita.app.as_str(),
                format!(
                    "{abre}, usado em {}",
                    dia_escrito(visita.visto_em).unwrap_or_default()
                ),
            )
        })
        .collect();
    format!("\n\nApps\n{}", tabela(&linhas))
}

fn app_em_json(visita: &Visita) -> serde_json::Value {
    json!({
        "name": visita.app,
        "format": visita.formato,
        "can_open": visita.consegue_abrir,
        "last_seen": dia_escrito(visita.visto_em).unwrap_or_default(),
    })
}
