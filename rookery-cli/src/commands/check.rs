use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{CheckDepth, CheckReport, DatabaseBackup, Problem, Reader, check, format_day};
use serde_json::{Value, json};

use crate::problems::{agrupar, em_json, escrever, um_a_um};

pub(crate) const CHECK: Comando = Comando {
    nome: "check",
    resumo: "Diz se está tudo bem com a biblioteca. Não muda nada e funciona com os apps abertos",
    argumentos: &[],
    opcoes: &[Opcao {
        nome: "quick",
        valor: None,
        resumo: "Confere só o tamanho dos arquivos, sem ler o conteúdo",
    }],
    exemplos: &["rookery check", "rookery check --quick --json"],
    fazer: conferir,
};

const COMO_TROCAR: &str = "\nPara trocar a atual por ela: rookery restore <cópia>. \
                           O banco atual é guardado antes.";

fn conferir(pedido: &Pedido) -> Result<Resposta, Falha> {
    let rigor = if pedido.tem("quick") {
        CheckDepth::Quick
    } else {
        CheckDepth::Full
    };
    let pasta = pedido.biblioteca()?;
    let exame = check(&pasta, rigor, &pedido.progresso("Conferindo"))?;
    let copia = Reader::open(&pasta)
        .and_then(|leitor| leitor.backup_from_another_library())
        .unwrap_or_default();
    let grupos = agrupar(&exame.problems);
    let dados = json!({
        "healthy": exame.is_ok(),
        "items": exame.items,
        "files": exame.originals,
        "bytes": exame.bytes,
        "summary": em_json(&grupos),
        "problems": um_a_um(&exame.problems),
        "other_library_copy": copia.as_ref().map_or(Ok(Value::Null), copia_em_json)?,
    });
    let mut aviso = copia.as_ref().map_or(Ok(String::new()), avisar)?;
    let recomecou = |problema| matches!(problema, &Problem::RestartedEmpty { .. });
    if copia.is_some() && !exame.problems.iter().any(recomecou) {
        aviso.push_str(COMO_TROCAR);
    }
    if exame.is_ok() {
        return Ok(Resposta::certa(
            dados,
            format!("Tudo bem. {} conferidos.{aviso}", tamanho(&exame)),
        ));
    }
    let proximo = if exame.problems.iter().any(Problem::is_repairable) {
        "Para ver o que o conserto faria: rookery repair --dry-run"
    } else {
        "O que falta só volta de uma cópia: rookery restore <cópia>"
    };
    let espere = if exame.problems.contains(&Problem::DamagedDatabase) {
        "Se a pasta ainda está sendo copiada ou sincronizada, espere terminar e confira de novo.\n"
    } else {
        ""
    };
    let texto = format!(
        "{} em {}.\n\n{}\n\n{espere}{proximo}{aviso}",
        contar(
            exame.problems.len(),
            "problema encontrado",
            "problemas encontrados"
        ),
        tamanho(&exame),
        escrever(&grupos),
    );
    Ok(Resposta::certa(dados, texto).com_codigo(Codigo::ProblemasEncontrados))
}

fn copia_em_json(copia: &DatabaseBackup) -> Result<Value, Falha> {
    Ok(json!({
        "path": copia.path,
        "date": format_day(copia.created_at)?,
        "items": copia.items,
    }))
}

fn avisar(copia: &DatabaseBackup) -> Result<String, Falha> {
    Ok(format!(
        "\n\nAviso: aqui há uma cópia de outra biblioteca, de {}, com {}:\n  {}",
        format_day(copia.created_at)?,
        contar(copia.items, "item", "itens"),
        copia.path.display(),
    ))
}

fn tamanho(exame: &CheckReport) -> String {
    format!(
        "{} e {}",
        contar(exame.items, "item", "itens"),
        contar(exame.originals, "arquivo", "arquivos")
    )
}
