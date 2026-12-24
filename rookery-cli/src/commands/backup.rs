use std::path::PathBuf;

use rookery_cli::{
    Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, contar, escrever_bytes,
};
use rookery_store::{Autor, Biblioteca, Copiado, Efeito};
use serde_json::json;

use crate::AUTOR;

pub(crate) const BACKUP: Comando = Comando {
    nome: "backup",
    resumo: "Copia a biblioteca inteira para outra pasta. Funciona com os apps abertos",
    argumentos: &[Argumento {
        nome: "destino",
        obrigatorio: true,
        resumo: "Uma pasta vazia ou que ainda não existe",
    }],
    opcoes: &[Opcao::SIMULAR],
    exemplos: &["rookery backup /Volumes/Disco/copia-de-dezembro"],
    fazer: copiar,
};

fn copiar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let destino = PathBuf::from(pedido.argumento(0).unwrap_or_default());
    let efeito = pedido.efeito();
    let biblioteca =
        Biblioteca::abrir(pedido.biblioteca()?, Autor::manutencao(AUTOR))?.com_efeito(efeito);
    let copiado = biblioteca.copiar_tudo(&destino, &pedido.progresso("Copiando"))?;
    let verbo = match efeito {
        Efeito::Gravar => "Copiei",
        Efeito::Simular => "Copiaria",
    };
    let avisos = avisar(&copiado);
    let resposta = Resposta::certa(
        json!({
            "applied": efeito == Efeito::Gravar,
            "path": destino,
            "files": copiado.originais,
            "bytes": copiado.bytes,
            "missing": copiado.faltando,
            "altered": copiado.alterados,
        }),
        format!(
            "{verbo} o banco e {} ({}) para {}{avisos}",
            contar(copiado.originais, "arquivo", "arquivos"),
            escrever_bytes(copiado.bytes),
            destino.display()
        ),
    );
    Ok(if avisos.is_empty() {
        resposta
    } else {
        resposta.com_codigo(Codigo::ProblemasEncontrados)
    })
}

pub(crate) fn avisar(copiado: &Copiado) -> String {
    let avisos = [
        (
            copiado.faltando,
            "arquivo já não estava",
            "arquivos já não estavam",
        ),
        (
            copiado.alterados,
            "arquivo estava alterado",
            "arquivos estavam alterados",
        ),
    ];
    avisos
        .into_iter()
        .filter(|(quantos, ..)| *quantos > 0)
        .map(|(quantos, um, varios)| {
            format!(
                "\n{} no lugar de origem. Veja com `rookery check`",
                contar(quantos, um, varios)
            )
        })
        .collect()
}
