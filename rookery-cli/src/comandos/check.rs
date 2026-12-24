use rookery_cli::{Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar};
use rookery_store::{Exame, Problema, Rigor, examinar};
use serde_json::json;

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

fn conferir(pedido: &Pedido) -> Result<Resposta, Falha> {
    let rigor = if pedido.tem("quick") {
        Rigor::Rapido
    } else {
        Rigor::Completo
    };
    let exame = examinar(
        &pedido.biblioteca()?,
        rigor,
        &pedido.progresso("Conferindo"),
    )?;
    let grupos = agrupar(&exame.problemas);
    let dados = json!({
        "healthy": exame.tudo_bem(),
        "items": exame.itens,
        "files": exame.originais,
        "bytes": exame.bytes,
        "summary": em_json(&grupos),
        "problems": um_a_um(&exame.problemas),
    });
    if exame.tudo_bem() {
        return Ok(Resposta::certa(
            dados,
            format!("Tudo bem. {} conferidos.", tamanho(&exame)),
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
        "{} em {}.\n\n{}\n\n{espere}{proximo}",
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

fn tamanho(exame: &Exame) -> String {
    format!(
        "{} e {}",
        contar(exame.itens, "item", "itens"),
        contar(exame.originais, "arquivo", "arquivos")
    )
}
