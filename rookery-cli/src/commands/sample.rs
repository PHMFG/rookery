use std::env;
use std::path::{Path, PathBuf};

use rookery_cli::{Argumento, Codigo, Comando, Falha, Opcao, Pedido, Resposta, escrever_numero};
use rookery_store::{Autor, Efeito};
use serde_json::json;

use crate::AUTOR;

const ITENS: usize = 1_000;

pub(crate) const SAMPLE: Comando = Comando {
    nome: "sample",
    resumo: "Cria uma biblioteca de mentira, para testar sem tocar na sua",
    argumentos: &[Argumento {
        nome: "destino",
        obrigatorio: true,
        resumo: "Uma pasta vazia ou que ainda não existe",
    }],
    opcoes: &[
        Opcao {
            nome: "items",
            valor: Some("número"),
            resumo: "Quantos itens criar. Sem dizer, 1.000",
        },
        Opcao::SIMULAR,
    ],
    exemplos: &["rookery sample /tmp/teste --items 5000"],
    fazer: criar,
};

fn criar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let destino = PathBuf::from(pedido.argumento(0).unwrap_or_default());
    let itens = pedido.numero("items", ITENS)?;
    let efeito = pedido.efeito();
    exigir_lugar_livre(&destino)?;
    if efeito == Efeito::Gravar {
        rookery_cli::criar_amostra(
            &destino,
            Autor::manutencao(AUTOR),
            itens,
            &pedido.progresso("Desenhando"),
        )?;
    }
    let verbo = match efeito {
        Efeito::Gravar => "Criei",
        Efeito::Simular => "Criaria",
    };
    Ok(Resposta::certa(
        json!({
            "applied": efeito == Efeito::Gravar,
            "path": destino,
            "items": itens,
        }),
        format!(
            "{verbo} uma biblioteca de teste com {} itens em {}",
            escrever_numero(itens),
            destino.display()
        ),
    ))
}

fn exigir_lugar_livre(destino: &Path) -> Result<(), Falha> {
    let ocupado = destino.exists()
        && destino
            .read_dir()
            .map_or(true, |mut entradas| entradas.next().is_some());
    if ocupado || dentro_de_uma_biblioteca(destino) {
        Err(Falha::nova(
            Codigo::Conflito,
            format!(
                "{} já tem alguma coisa, ou fica dentro de uma biblioteca",
                destino.display()
            ),
            "escolha uma pasta vazia ou que ainda não existe",
        ))
    } else {
        Ok(())
    }
}

fn dentro_de_uma_biblioteca(destino: &Path) -> bool {
    let inteiro =
        env::current_dir().map_or_else(|_| destino.to_path_buf(), |aqui| aqui.join(destino));
    let existente = inteiro
        .ancestors()
        .find_map(|acima| acima.canonicalize().ok());
    existente.is_some_and(|existente| {
        existente
            .ancestors()
            .any(|acima| acima.join("rookery.db").is_file())
    })
}
