use std::env::consts::ARCH;
use std::fs;

use rookery_cli::{
    Comando, Falha, Pedido, Resposta, contar, escrever_bytes, escrever_numero, tabela,
};
use rookery_report::{CrashReport, read_reports, user_folder};
use rookery_store::{CheckDepth, FileKind, Reader, Summary, check, format_day, in_use};
use serde_json::{Value, json};

use crate::VERSAO;
use crate::problems::{agrupar, em_json, escrever};

const QUEDAS_MOSTRADAS: usize = 3;
const FUNCOES_MOSTRADAS: usize = 12;

pub(crate) const DIAGNOSE: Comando = Comando {
    nome: "diagnose",
    resumo: "Escreve um texto para colar em uma issue, sem nome de arquivo, etiqueta nem conteúdo seu",
    argumentos: &[],
    opcoes: &[],
    exemplos: &["rookery diagnose", "rookery diagnose | pbcopy"],
    fazer: diagnosticar,
};

fn diagnosticar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let pasta = pedido.biblioteca()?;
    let aberta = in_use(&pasta);
    let resumo = Reader::open(&pasta).and_then(|leitor| leitor.summary());
    let exame = check(&pasta, CheckDepth::Quick, &|_, _| {});
    let quedas = user_folder().map_or_else(Vec::new, |pasta| read_reports(&pasta));
    let quedas = &quedas[..quedas.len().min(QUEDAS_MOSTRADAS)];
    let macos = versao_do_macos();
    let (problemas, conferencia) = match &exame {
        Ok(exame) => {
            let grupos = agrupar(&exame.problems);
            let texto = if exame.is_ok() {
                "tudo bem".to_owned()
            } else {
                format!("problemas\n{}", escrever(&grupos))
            };
            (em_json(&grupos), texto)
        }
        Err(erro) => {
            let falha = codigo(erro);
            (
                json!([{ "code": falha, "count": 1 }]),
                format!("falhou ({falha})"),
            )
        }
    };
    let biblioteca = match &resumo {
        Ok(resumo) => tabela(&linhas(resumo, aberta)),
        Err(erro) => format!("  não abriu ({})", codigo(erro)),
    };
    let texto = format!(
        "rookery {VERSAO}, macOS {macos}, {ARCH}\n\nBiblioteca\n{biblioteca}\n\n\
         Conferência rápida: {conferencia}\n\n{}",
        escrever_quedas(quedas)
    );
    Ok(Resposta::certa(
        json!({
            "rookery": VERSAO,
            "macos": macos,
            "arch": ARCH,
            "in_use": aberta,
            "library": resumo.ok().as_ref().map(resumo_em_json),
            "problems": problemas,
            "crashes": quedas.iter().map(queda_em_json).collect::<Vec<_>>(),
        }),
        texto,
    ))
}

fn codigo(erro: &rookery_store::Error) -> &'static str {
    use rookery_store::Error;
    match erro {
        Error::Database(_) => "database",
        Error::File { .. } => "file",
        Error::AppTooOld { .. } => "app_too_old",
        Error::OutdatedFormat { .. } => "old_format",
        Error::LibraryNotFound { .. } => "library_not_found",
        Error::LibraryInUse => "library_in_use",
        Error::DiskFull { .. } => "disk_full",
        _ => "other",
    }
}

fn linhas(resumo: &Summary, aberta: bool) -> Vec<(&'static str, String)> {
    let tipos: Vec<String> = resumo
        .by_kind
        .iter()
        .map(|(tipo, quantos)| format!("{} {}", escrever_numero(*quantos), nome(*tipo)))
        .collect();
    vec![
        (
            "Formato",
            format!(
                "{} (mínimo {})",
                resumo.format.current, resumo.format.minimum
            ),
        ),
        ("Itens", escrever_numero(resumo.items)),
        ("Tipos", tipos.join(", ")),
        ("Lixeira", escrever_numero(resumo.trashed)),
        (
            "Organização",
            format!(
                "{} e {}",
                contar(resumo.folders, "pasta", "pastas"),
                contar(resumo.tags, "etiqueta", "etiquetas")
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
        ("Banco", escrever_bytes(resumo.database_bytes)),
        ("Miniaturas", escrever_bytes(resumo.thumbnail_bytes)),
        ("Aberta", if aberta { "sim" } else { "não" }.to_owned()),
    ]
}

const fn nome(tipo: FileKind) -> &'static str {
    match tipo {
        FileKind::Image => "imagens",
        FileKind::Video => "vídeos",
        FileKind::Audio => "áudios",
        FileKind::Font => "fontes",
        FileKind::Model3d => "modelos 3D",
        FileKind::Document => "documentos",
        FileKind::Other => "outros",
    }
}

fn escrever_quedas(quedas: &[CrashReport]) -> String {
    if quedas.is_empty() {
        return "Nenhuma queda guardada.".to_owned();
    }
    let escritas: Vec<String> = quedas
        .iter()
        .map(|queda| {
            let funcoes: Vec<&str> = queda
                .functions
                .iter()
                .take(FUNCOES_MOSTRADAS)
                .map(String::as_str)
                .collect();
            format!(
                "{} {} em {}, {}:{}\n    {}",
                queda.app,
                queda.version,
                format_day(queda.at).unwrap_or_default(),
                queda.file,
                queda.line,
                funcoes.join("\n    ")
            )
        })
        .collect();
    format!("Últimas quedas\n  {}", escritas.join("\n  "))
}

fn queda_em_json(queda: &CrashReport) -> Value {
    json!({
        "app": queda.app,
        "version": queda.version,
        "day": format_day(queda.at).unwrap_or_default(),
        "file": queda.file,
        "line": queda.line,
        "functions": queda.functions,
    })
}

fn resumo_em_json(resumo: &Summary) -> Value {
    json!({
        "format": { "current": resumo.format.current, "minimum": resumo.format.minimum },
        "items": resumo.items,
        "in_trash": resumo.trashed,
        "folders": resumo.folders,
        "tags": resumo.tags,
        "files": resumo.originals,
        "bytes": resumo.bytes,
        "database_bytes": resumo.database_bytes,
        "thumbnail_bytes": resumo.thumbnail_bytes,
        "types": resumo
            .by_kind
            .iter()
            .map(|(tipo, quantos)| json!({ "type": tipo, "count": quantos }))
            .collect::<Vec<_>>(),
    })
}

fn versao_do_macos() -> String {
    fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
        .ok()
        .and_then(|plist| {
            let (_, depois) = plist.split_once("<key>ProductVersion</key>")?;
            let (_, depois) = depois.split_once("<string>")?;
            Some(depois.split_once("</string>")?.0.to_owned())
        })
        .unwrap_or_else(|| "desconhecido".to_owned())
}
