mod comum;

use std::collections::HashSet;
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use comum::{abrir_como, pasta, texto};
use rookery_store::{Autor, ItemId, Leitor, Problema, Rigor, examinar};

const PASTA_DO_FILHO: &str = "ROOKERY_PASTA_DO_FILHO";
const QUEDAS: &str = "ROOKERY_QUEDAS";
const QUEDAS_PADRAO: usize = 100;
const BIBLIOTECAS: usize = 8;

#[test]
fn filho_que_grava_ate_ser_fechado() {
    let Some(raiz) = env::var_os(PASTA_DO_FILHO) else {
        return;
    };
    let raiz = Path::new(&raiz);
    let mut biblioteca = abrir_como(&raiz.join("biblioteca"), Autor::tela("filho"));
    let mut saida = std::io::stdout();
    for numero in 0..u64::MAX {
        let conteudo = format!("{}-{numero}", std::process::id()).repeat(20_000);
        let origem = texto(raiz, "origem.txt", &conteudo);
        let item = biblioteca.guardar(&origem).unwrap().item();
        writeln!(saida, "\nguardou {item}").unwrap();
        biblioteca.etiquetar(&[item], &["filho", "queda"]).unwrap();
        writeln!(saida, "\netiquetou {item}").unwrap();
    }
}

#[test]
fn fechar_a_forca_durante_a_gravacao_nao_perde_nem_deixa_pela_metade() {
    let quedas = env::var(QUEDAS)
        .ok()
        .and_then(|texto| texto.parse().ok())
        .unwrap_or(QUEDAS_PADRAO);
    let guardados: usize = thread::scope(|linhas| {
        let tarefas: Vec<_> = (0..BIBLIOTECAS)
            .map(|numero| {
                let parte = quedas / BIBLIOTECAS + usize::from(numero < quedas % BIBLIOTECAS);
                linhas.spawn(move || derrubar(parte, numero))
            })
            .collect();
        tarefas
            .into_iter()
            .map(|tarefa| tarefa.join().expect("nenhuma biblioteca se perdeu"))
            .sum()
    });
    assert!(
        guardados >= quedas / 2,
        "só {guardados} gravações em {quedas} quedas"
    );
}

fn derrubar(quedas: usize, semente: usize) -> usize {
    let raiz = pasta();
    let biblioteca = raiz.path().join("biblioteca");
    let (mut guardados, mut etiquetados) = (HashSet::new(), HashSet::new());
    for queda in 0..quedas {
        let tempo = Duration::from_micros(((queda * 7_919 + semente * 104_729) % 40_000) as u64);
        for linha in viver_e_cair(raiz.path(), tempo) {
            match linha.split_once(' ') {
                Some(("guardou", item)) => guardados.insert(
                    item.parse::<ItemId>()
                        .expect("o teste prepara o que precisa"),
                ),
                Some(("etiquetou", item)) => {
                    etiquetados.insert(item.parse().expect("o teste prepara o que precisa"))
                }
                _ => false,
            };
        }
        conferir(&biblioteca, &guardados, &etiquetados);
    }
    let exame =
        examinar(&biblioteca, Rigor::Completo, &|_, _| {}).expect("o teste prepara o que precisa");
    assert!(
        exame.problemas.iter().all(|problema| matches!(
            problema,
            Problema::EntradaAbandonada { .. } | Problema::ArquivoSemRegistro { .. }
        )),
        "{:?}",
        exame.problemas
    );
    println!(
        "{quedas} quedas, {} gravações, {} cortadas no meio",
        guardados.len(),
        exame.problemas.len()
    );
    guardados.len()
}

fn viver_e_cair(raiz: &Path, depois_da_primeira: Duration) -> Vec<String> {
    let mut filho = Command::new(env::current_exe().expect("o teste prepara o que precisa"))
        .args(["--exact", "filho_que_grava_ate_ser_fechado", "--nocapture"])
        .env(PASTA_DO_FILHO, raiz)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("o teste prepara o que precisa");
    let saida = BufReader::new(filho.stdout.take().expect("o teste prepara o que precisa"));
    let leitura =
        thread::spawn(move || saida.lines().map_while(Result::ok).collect::<Vec<String>>());
    thread::sleep(Duration::from_millis(12) + depois_da_primeira);
    filho.kill().expect("o teste prepara o que precisa");
    filho.wait().expect("o teste prepara o que precisa");
    leitura.join().expect("o teste prepara o que precisa")
}

fn conferir(biblioteca: &Path, guardados: &HashSet<ItemId>, etiquetados: &HashSet<ItemId>) {
    if guardados.is_empty() {
        return;
    }
    let leitor = Leitor::abrir(biblioteca).expect("o teste prepara o que precisa");
    let presentes: HashSet<ItemId> = leitor
        .identificadores(&Default::default())
        .expect("o teste prepara o que precisa")
        .into_iter()
        .collect();
    assert!(guardados.is_subset(&presentes));
    for item in presentes {
        let ficha = leitor.ficha(item).expect("o teste prepara o que precisa");
        assert_eq!(
            ficha
                .original
                .metadata()
                .expect("o teste prepara o que precisa")
                .len(),
            ficha.bytes
        );
        assert!(!etiquetados.contains(&item) || ficha.etiquetas.len() == 2);
        assert!(ficha.etiquetas.is_empty() || ficha.etiquetas.len() == 2);
    }
}
