mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::{abrir_como, guardar_texto, pasta, texto};
use rookery_store::{Autor, Biblioteca, Efeito, Erro, Leitor, Rigor, examinar};

const APPS: usize = 3;
const POR_APP: usize = 1_000;

#[test]
fn tres_programas_gravam_mil_itens_cada_um_e_os_tres_mil_estao_la() {
    let (fora, dentro) = (pasta(), pasta());
    thread::scope(|linhas| {
        for app in 0..APPS {
            let (fora, dentro) = (fora.path(), dentro.path());
            linhas.spawn(move || {
                let mut biblioteca = abrir_como(dentro, Autor::tela(format!("app {app}")));
                for numero in 0..POR_APP {
                    let nome = format!("{app}-{numero}.txt");
                    let origem = texto(fora, &nome, &nome);
                    biblioteca
                        .guardar(&origem)
                        .expect("quem chega depois espera a vez");
                }
            });
        }
    });
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    assert_eq!(leitor.quantos().unwrap(), APPS * POR_APP);
    assert_eq!(leitor.mudancas_desde(0).unwrap().len(), APPS * POR_APP);
    drop(leitor);
    let exame = examinar(dentro.path(), Rigor::Completo, &|_, _| {}).unwrap();
    assert!(exame.tudo_bem(), "{:?}", exame.problemas);
}

#[test]
fn arquivo_guardado_por_um_app_aparece_no_outro_em_menos_de_100_ms() {
    let dentro = pasta();
    let mut um = abrir_como(dentro.path(), Autor::tela("um"));
    let outro = Leitor::abrir(dentro.path()).unwrap();
    let mut vigia = outro.vigia().unwrap();
    assert!(!vigia.esperar(Duration::from_millis(20)).unwrap());
    let mut piores = Vec::new();
    for numero in 0..20 {
        let visto = thread::scope(|linhas| {
            let espera = linhas.spawn(|| {
                assert!(vigia.esperar(Duration::from_secs(5)).unwrap());
                (Instant::now(), outro_conta(dentro.path()))
            });
            thread::sleep(Duration::from_millis(15));
            guardar_texto(&mut um, &format!("{numero}.txt"), &numero.to_string());
            let gravado = Instant::now();
            let (acordou, total) = espera.join().unwrap();
            assert_eq!(total, numero + 1);
            acordou.saturating_duration_since(gravado)
        });
        piores.push(visto);
    }
    let pior = piores.into_iter().max().unwrap();
    assert!(pior < Duration::from_millis(100), "{pior:?}");
}

fn outro_conta(pasta: &std::path::Path) -> usize {
    Leitor::abrir(pasta)
        .expect("o teste prepara o que precisa")
        .quantos()
        .expect("o teste prepara o que precisa")
}

#[test]
fn um_app_nao_altera_os_dados_do_outro() {
    let dentro = pasta();
    let mut um = abrir_como(dentro.path(), Autor::tela("um"));
    let mut dois = abrir_como(dentro.path(), Autor::tela("dois"));
    um.guardar_dado("tema", b"escuro").unwrap();
    dois.guardar_dado("tema", b"claro").unwrap();
    dois.apagar_dado("tema").unwrap();
    let leitor = um.leitor().unwrap();
    assert_eq!(leitor.dado("um", "tema").unwrap().unwrap(), b"escuro");
    assert_eq!(leitor.dado("dois", "tema").unwrap(), None);
    assert_ne!(um.pasta_do_app().unwrap(), dois.pasta_do_app().unwrap());
}

#[test]
fn leitura_continua_durante_uma_gravacao_longa() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir_como(dentro.path(), Autor::tela("um"));
    let leitor = biblioteca.leitor().unwrap();
    let origem = texto(fora.path(), "a.txt", "um");
    let preparado = Biblioteca::preparar(dentro.path(), &origem).unwrap();
    let (pior, leituras, gravando) = thread::scope(|linhas| {
        let comeco = Instant::now();
        let gravacao = linhas.spawn(|| {
            let muitos = std::iter::repeat_n(&preparado, 20_000);
            biblioteca.registrar(muitos).unwrap();
        });
        let (mut pior, mut leituras) = (Duration::ZERO, 0);
        while !gravacao.is_finished() {
            let inicio = Instant::now();
            let vistos = leitor.quantos().unwrap();
            pior = pior.max(inicio.elapsed());
            leituras += 1;
            assert!(vistos == 0 || vistos == 20_000);
        }
        (pior, leituras, comeco.elapsed())
    });
    assert!(leituras > 20, "só {leituras} leituras em {gravando:?}");
    assert!(
        pior < gravando / 4,
        "uma leitura esperou {pior:?} de {gravando:?}"
    );
}

#[test]
fn simulacao_responde_igual_e_nao_grava_nada() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = texto(fora.path(), "a.txt", "um");
    let mut simulado = abrir_como(dentro.path(), Autor::terminal("um")).com_efeito(Efeito::Simular);
    assert!(simulado.guardar(&origem).is_ok());
    assert!(simulado.criar_pasta("Nova", None).is_ok());
    assert!(simulado.guardar_dado("a", b"b").is_ok());
    assert!(matches!(
        simulado.criar_pasta(" ", None),
        Err(Erro::NomeVazio)
    ));
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    assert_eq!(leitor.quantos().unwrap(), 0);
    assert!(leitor.pastas().unwrap().is_empty());
    assert!(leitor.historico(9).unwrap().is_empty());
    assert_eq!(leitor.dado("um", "a").unwrap(), None);
    assert!(common::arquivos(&dentro.path().join("originais")).is_empty());
}

#[test]
fn apps_que_criam_a_biblioteca_ao_mesmo_tempo_entram_todos() {
    for _ in 0..150 {
        let dentro = pasta();
        let respostas: Vec<_> = thread::scope(|linhas| {
            let tarefas: Vec<_> = (0..6)
                .map(|numero| {
                    let raiz = dentro.path();
                    linhas.spawn(move || {
                        thread::sleep(Duration::from_micros(numero * 150));
                        Biblioteca::abrir_ou_criar(raiz, Autor::tela(format!("app {numero}")))
                            .map(drop)
                    })
                })
                .collect();
            tarefas
                .into_iter()
                .map(|tarefa| tarefa.join().unwrap())
                .collect()
        });
        assert!(respostas.iter().all(Result::is_ok), "{respostas:?}");
    }
}
