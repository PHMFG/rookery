use rookery_cli::{
    Comando, Falha, Pedido, Resposta, contar, escrever_bytes, escrever_numero, tabela,
};
use rookery_store::{AppVisit, Reader, Summary, format_day, in_use};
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
    let aberta = in_use(&pasta);
    let leitor = Reader::open(&pasta)?;
    let resumo = leitor.summary()?;
    let dados = json!({
        "path": leitor.folder(),
        "id": leitor.id()?,
        "in_use": aberta,
        "format": { "current": resumo.format.current, "minimum": resumo.format.minimum },
        "items": resumo.items,
        "in_trash": resumo.trashed,
        "folders": resumo.folders,
        "tags": resumo.tags,
        "files": resumo.originals,
        "bytes": resumo.bytes,
        "database_bytes": resumo.database_bytes,
        "thumbnail_bytes": resumo.thumbnail_bytes,
        "apps": resumo.apps.iter().map(app_em_json).collect::<Vec<_>>(),
    });
    let texto = format!(
        "Biblioteca em {}\n\n{}{}",
        leitor.folder().display(),
        tabela(&linhas(&resumo, aberta)),
        apps(&resumo.apps),
    );
    Ok(Resposta::certa(dados, texto))
}

fn linhas(resumo: &Summary, aberta: bool) -> [(&'static str, String); 6] {
    [
        (
            "Itens",
            format!(
                "{}, mais {} na lixeira",
                escrever_numero(resumo.items),
                escrever_numero(resumo.trashed)
            ),
        ),
        (
            "Arquivos",
            format!(
                "{}, {}",
                escrever_numero(resumo.originals),
                escrever_bytes(resumo.bytes)
            ),
        ),
        (
            "Organização",
            format!(
                "{} e {}",
                contar(resumo.folders, "pasta", "pastas"),
                contar(resumo.tags, "etiqueta", "etiquetas")
            ),
        ),
        (
            "Banco",
            format!(
                "{}, mais {} de miniaturas",
                escrever_bytes(resumo.database_bytes),
                escrever_bytes(resumo.thumbnail_bytes)
            ),
        ),
        (
            "Formato",
            format!(
                "versão {}, abre em apps a partir da {}",
                resumo.format.current, resumo.format.minimum
            ),
        ),
        (
            "Em uso agora",
            if aberta { "sim" } else { "não" }.to_owned(),
        ),
    ]
}

fn apps(visitas: &[AppVisit]) -> String {
    if visitas.is_empty() {
        return String::new();
    }
    let linhas: Vec<(&str, String)> = visitas
        .iter()
        .map(|visita| {
            let abre = if visita.can_open {
                "consegue abrir"
            } else {
                "precisa ser atualizado"
            };
            (
                visita.app.as_str(),
                format!(
                    "{abre}, usado em {}",
                    format_day(visita.seen_at).unwrap_or_default()
                ),
            )
        })
        .collect();
    format!("\n\nApps\n{}", tabela(&linhas))
}

fn app_em_json(visita: &AppVisit) -> serde_json::Value {
    json!({
        "name": visita.app,
        "format": visita.format,
        "can_open": visita.can_open,
        "last_seen": format_day(visita.seen_at).unwrap_or_default(),
    })
}
