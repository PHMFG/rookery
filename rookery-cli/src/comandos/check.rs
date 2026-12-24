use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{CopiaDoBanco, Exame, Leitor, Problema, Rigor, dia_escrito, examinar};
use serde_json::{Value, json};

use crate::problemas::{agrupar, em_json, escrever, um_a_um};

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
        Rigor::Rapido
    } else {
        Rigor::Completo
    };
    let pasta = pedido.biblioteca()?;
    let exame = examinar(&pasta, rigor, &pedido.progresso("Conferindo"))?;
    let copia = Leitor::abrir(&pasta)
        .and_then(|leitor| leitor.copia_de_outra_biblioteca())
        .unwrap_or_default();
    let grupos = agrupar(&exame.problemas);
    let dados = json!({
        "healthy": exame.tudo_bem(),
        "items": exame.itens,
        "files": exame.originais,
        "bytes": exame.bytes,
        "summary": em_json(&grupos),
        "problems": um_a_um(&exame.problemas),
        "other_library_copy": copia.as_ref().map_or(Ok(Value::Null), copia_em_json)?,
    });
    let mut aviso = copia.as_ref().map_or(Ok(String::new()), avisar)?;
    let recomecou = |problema| matches!(problema, &Problema::RecomecouVazia { .. });
    if copia.is_some() && !exame.problemas.iter().any(recomecou) {
        aviso.push_str(COMO_TROCAR);
    }
    if exame.tudo_bem() {
        return Ok(Resposta::certa(
            dados,
            format!("Tudo bem. {} conferidos.{aviso}", tamanho(&exame)),
        ));
    }
    let proximo = if exame.problemas.iter().any(Problema::tem_conserto) {
        "Para ver o que o conserto faria: rookery repair --dry-run"
    } else {
        "O que falta só volta de uma cópia: rookery restore <cópia>"
    };
    let espere = if exame.problemas.contains(&Problema::BancoDanificado) {
        "Se a pasta ainda está sendo copiada ou sincronizada, espere terminar e confira de novo.\n"
    } else {
        ""
    };
    let texto = format!(
        "{} em {}.\n\n{}\n\n{espere}{proximo}{aviso}",
        contar(
            exame.problemas.len(),
            "problema encontrado",
            "problemas encontrados"
        ),
        tamanho(&exame),
        escrever(&grupos),
    );
    Ok(Resposta::certa(dados, texto).com_codigo(Codigo::ProblemasEncontrados))
}

fn copia_em_json(copia: &CopiaDoBanco) -> Result<Value, Falha> {
    Ok(json!({
        "path": copia.caminho,
        "date": dia_escrito(copia.feita_em)?,
        "items": copia.itens,
    }))
}

fn avisar(copia: &CopiaDoBanco) -> Result<String, Falha> {
    Ok(format!(
        "\n\nAviso: aqui há uma cópia de outra biblioteca, de {}, com {}:\n  {}",
        dia_escrito(copia.feita_em)?,
        contar(copia.itens, "item", "itens"),
        copia.caminho.display(),
    ))
}

fn tamanho(exame: &Exame) -> String {
    format!(
        "{} e {}",
        contar(exame.itens, "item", "itens"),
        contar(exame.originais, "arquivo", "arquivos")
    )
}
