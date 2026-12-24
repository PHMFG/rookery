use std::backtrace::Backtrace;
use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::crash_report::{Identidade, Relato, guardar};

const PARTES_DO_CAMINHO: usize = 3;
const FUNCOES_GUARDADAS: usize = 60;

thread_local! {
    static PROTEGIDO: Cell<bool> = const { Cell::new(false) };
}

pub fn instalar(identidade: Identidade, pasta: PathBuf) {
    let anterior = panic::take_hook();
    panic::set_hook(Box::new(move |queda| {
        if PROTEGIDO.get() {
            return;
        }
        let _ = guardar(&pasta, &relatar(&identidade, queda));
        anterior(queda);
    }));
}

pub fn tentar<T>(fazer: impl FnOnce() -> T) -> Option<T> {
    let antes = PROTEGIDO.replace(true);
    let resposta = panic::catch_unwind(AssertUnwindSafe(fazer)).ok();
    PROTEGIDO.set(antes);
    resposta
}

fn relatar(identidade: &Identidade, queda: &PanicHookInfo<'_>) -> Relato {
    let (arquivo, linha) = queda.location().map_or((String::new(), 0), |lugar| {
        (encurtar(lugar.file()), lugar.line())
    });
    Relato {
        app: identidade.app.clone(),
        versao: identidade.versao.clone(),
        em: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |desde| desde.as_millis() as i64),
        arquivo,
        linha,
        funcoes: funcoes(&Backtrace::force_capture().to_string()),
    }
}

fn encurtar(caminho: &str) -> String {
    let partes: Vec<&str> = caminho.split('/').collect();
    partes[partes.len().saturating_sub(PARTES_DO_CAMINHO)..].join("/")
}

fn funcoes(pilha: &str) -> Vec<String> {
    let nomes: Vec<String> = pilha.lines().filter_map(nome_da_funcao).collect();
    let inicio = nomes
        .iter()
        .rposition(|nome| nome.contains("panicking::") || nome.contains("begin_unwind"))
        .map_or(0, |posicao| posicao + 1);
    nomes
        .into_iter()
        .skip(inicio)
        .take(FUNCOES_GUARDADAS)
        .collect()
}

fn nome_da_funcao(linha: &str) -> Option<String> {
    let (numero, nome) = linha.trim_start().split_once(": ")?;
    numero.parse::<u32>().ok()?;
    Some(nome.trim().to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn caminho_do_mac_de_quem_compilou_nao_aparece() {
        assert_eq!(
            encurtar("/Users/alguem/projetos/rookery-ui/src/button.rs"),
            "rookery-ui/src/button.rs"
        );
        assert_eq!(encurtar("src/button.rs"), "src/button.rs");
    }

    #[test]
    fn pilha_vira_so_nomes_a_partir_da_queda() {
        let pilha = "   0: std::backtrace::Backtrace::create\n             at /Users/alguem/a.rs:1\n   1: core::panicking::panic_fmt\n   2: app::abrir\n             at ./src/main.rs:9:5\n   3: app::main\n";
        assert_eq!(funcoes(pilha), ["app::abrir", "app::main"]);
    }
}
