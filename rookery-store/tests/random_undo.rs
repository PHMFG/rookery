mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use common::{abrir_como, guardar_texto, pasta, texto};
use rookery_store::{
    AnotacaoId, Autor, Avaliacao, Biblioteca, Consulta, ConsultaId, Efeito, Erro, Gesto, ItemId,
    PastaId, Ponto, Preparado, Problema, Rigor, examinar,
};
use rusqlite::Connection;
use rusqlite::types::Value;

const TABELAS: [(&str, &str); 8] = [
    ("item", "ordem"),
    ("pasta", "hex(id)"),
    ("etiqueta", "hex(id)"),
    ("item_pasta", "item || ' ' || hex(pasta)"),
    ("item_etiqueta", "item || ' ' || hex(etiqueta)"),
    (
        "item_versao",
        "item || ' ' || hex(impressao) || ' ' || trocada_em",
    ),
    ("consulta_salva", "hex(id)"),
    ("anotacao", "hex(id)"),
];
const NOMES: [&str; 6] = ["céu", "Ceu", "mar", "praia azul", "rua", "gato"];

type Chave = (&'static str, String, String);
type Retrato = BTreeMap<Chave, Value>;

struct Acaso(u64);

impl Acaso {
    fn ate(&mut self, fim: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % fim
    }

    fn um<T: Copy>(&mut self, lista: &[T]) -> Option<T> {
        (!lista.is_empty()).then(|| lista[self.ate(lista.len())])
    }

    fn ponto(&mut self) -> Ponto {
        let mut lado = || self.ate(1001) as f32 / 1000.0;
        Ponto::novo(lado(), lado()).expect("o ponto cai na imagem")
    }

    fn alguns<T: Copy>(&mut self, lista: &[T]) -> Vec<T> {
        (0..=self.ate(3)).filter_map(|_| self.um(lista)).collect()
    }
}

struct Mundo {
    itens: Vec<ItemId>,
    pastas: Vec<PastaId>,
    consultas: Vec<ConsultaId>,
    anotacoes: Vec<AnotacaoId>,
    conteudos: Vec<Preparado>,
}

fn retratar(conexao: &Connection) -> Retrato {
    let mut retrato = Retrato::new();
    for (tabela, chave) in TABELAS {
        let mut consulta = conexao
            .prepare(&format!("SELECT {chave} || '', * FROM {tabela}"))
            .expect("o teste prepara o que precisa");
        let colunas: Vec<String> = consulta.column_names().map(str::to_owned).collect();
        let mut linhas = consulta.query([]).expect("o teste prepara o que precisa");
        while let Some(linha) = linhas.next().expect("o teste prepara o que precisa") {
            for (posicao, coluna) in colunas.iter().enumerate().skip(1) {
                retrato.insert(
                    (
                        tabela,
                        linha.get(0).expect("o teste prepara o que precisa"),
                        coluna.clone(),
                    ),
                    linha.get(posicao).expect("o teste prepara o que precisa"),
                );
            }
        }
    }
    retrato
}

fn textos(conexao: &Connection) -> Vec<(i64, String)> {
    conexao
        .prepare("SELECT item, conteudo FROM texto ORDER BY item")
        .expect("o teste prepara o que precisa")
        .query_map([], |linha| Ok((linha.get(0)?, linha.get(1)?)))
        .expect("o teste prepara o que precisa")
        .map(Result::unwrap)
        .collect()
}

fn mexer(
    biblioteca: &mut Biblioteca,
    acaso: &mut Acaso,
    mundo: &mut Mundo,
) -> Result<&'static str, (&'static str, Erro)> {
    let itens = acaso.alguns(&mundo.itens);
    let item = itens[0];
    let nome = acaso.um(&NOMES).expect("o teste prepara o que precisa");
    let outro_nome = acaso.um(&NOMES).expect("o teste prepara o que precisa");
    let pasta = acaso.um(&mundo.pastas);
    let mae = acaso.um(&mundo.pastas).filter(|_| acaso.ate(4) > 0);
    let (gesto, resposta) = match (acaso.ate(26), pasta) {
        (0, _) => ("renomear", biblioteca.renomear(item, nome)),
        (1, _) => ("anotar", biblioteca.anotar(item, outro_nome)),
        (2, _) => {
            let estrelas =
                Avaliacao::nova(acaso.ate(6) as u8).expect("o teste prepara o que precisa");
            ("avaliar", biblioteca.avaliar(&itens, estrelas))
        }
        (3 | 4, _) => (
            "etiquetar",
            biblioteca.etiquetar(&itens, &[nome, outro_nome]),
        ),
        (5 | 6, _) => ("tirar etiqueta", biblioteca.tirar_etiqueta(&itens, nome)),
        (7, _) => (
            "renomear etiqueta",
            biblioteca.renomear_etiqueta(nome, outro_nome),
        ),
        (8, _) => (
            "mandar para a lixeira",
            biblioteca.mandar_para_lixeira(&itens[..1]),
        ),
        (9 | 10, _) => (
            "trazer da lixeira",
            biblioteca.trazer_da_lixeira(&itens[..1]),
        ),
        (11, _) => {
            let novo = acaso.ate(mundo.conteudos.len());
            (
                "trocar conteúdo",
                biblioteca.trocar_conteudo(item, &mundo.conteudos[novo]),
            )
        }
        (12, _) => {
            let resposta = biblioteca.salvar_consulta(nome, &Consulta::default());
            (
                "salvar consulta",
                resposta.map(|id| mundo.consultas.push(id)),
            )
        }
        (13, _) if !mundo.consultas.is_empty() => {
            let consulta = acaso
                .um(&mundo.consultas)
                .expect("o teste prepara o que precisa");
            ("apagar consulta", biblioteca.apagar_consulta(consulta))
        }
        (14, Some(pasta)) => ("mover pasta", biblioteca.mover_pasta(pasta, mae)),
        (15, Some(pasta)) => ("apagar pasta", biblioteca.apagar_pasta(pasta)),
        (16, Some(pasta)) => ("trazer pasta", biblioteca.trazer_pasta(pasta)),
        (17, Some(pasta)) => ("pôr na pasta", biblioteca.por_na_pasta(&itens, pasta)),
        (18, Some(pasta)) => ("tirar da pasta", biblioteca.tirar_da_pasta(&itens, pasta)),
        (19, _) => {
            let nomes: Vec<_> = itens.iter().copied().zip([nome, outro_nome]).collect();
            ("renomear vários", biblioteca.renomear_varios(&nomes))
        }
        (20, _) => {
            let sai = acaso.um(&mundo.itens).expect("há itens");
            ("juntar", biblioteca.juntar(item, &[sai]))
        }
        (21 | 22, _) => {
            let resposta = biblioteca.criar_anotacao(item, acaso.ponto(), nome);
            (
                "criar anotação",
                resposta.map(|id| mundo.anotacoes.push(id)),
            )
        }
        (23..=25, _) if !mundo.anotacoes.is_empty() => {
            let anotacao = acaso.um(&mundo.anotacoes).expect("há anotações");
            match acaso.ate(3) {
                0 => (
                    "mudar anotação",
                    biblioteca.mudar_anotacao(anotacao, outro_nome),
                ),
                1 => (
                    "mover anotação",
                    biblioteca.mover_anotacao(anotacao, acaso.ponto()),
                ),
                _ => ("apagar anotação", biblioteca.apagar_anotacao(anotacao)),
            }
        }
        _ => {
            let resposta = biblioteca.criar_pasta(nome, mae);
            ("criar pasta", resposta.map(|id| mundo.pastas.push(id)))
        }
    };
    resposta.map(|()| gesto).map_err(|erro| (gesto, erro))
}

fn mundo(raiz: &Path, biblioteca: &mut Biblioteca) -> Mundo {
    let fora = pasta();
    Mundo {
        itens: (0..6)
            .map(|numero| guardar_texto(biblioteca, &format!("{numero}.txt"), &numero.to_string()))
            .collect(),
        pastas: Vec::new(),
        consultas: Vec::new(),
        anotacoes: Vec::new(),
        conteudos: (0..4)
            .map(|numero| {
                let origem = texto(fora.path(), "novo.txt", &format!("versão {numero}"));
                Biblioteca::preparar(raiz, &origem).expect("o teste prepara o que precisa")
            })
            .collect(),
    }
}

fn problemas(raiz: &Path) -> Vec<Problema> {
    examinar(raiz, Rigor::Completo, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problemas
        .into_iter()
        .filter(|problema| !matches!(problema, Problema::ArquivoSemRegistro { .. }))
        .collect()
}

fn diferentes(antes: &Retrato, depois: &Retrato) -> BTreeSet<Chave> {
    antes
        .keys()
        .chain(depois.keys())
        .filter(|chave| antes.get(chave) != depois.get(chave))
        .cloned()
        .collect()
}

fn em_varias_linhas(sementes: usize, provar: impl Fn(u64) + Sync) {
    let linhas = 6;
    std::thread::scope(|escopo| {
        for linha in 0..linhas {
            let provar = &provar;
            escopo.spawn(move || {
                for semente in (linha..sementes).step_by(linhas) {
                    provar((semente as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                }
            });
        }
    });
}

fn conferir(
    banco: &Connection,
    esperado: &(Retrato, Vec<(i64, String)>),
    sentido: &str,
    gesto: &str,
    feito: Gesto,
) {
    let agora = retratar(banco);
    let mudou = diferentes(&esperado.0, &agora);
    assert!(mudou.is_empty(), "{sentido} {gesto} ({feito:?}): {mudou:?}");
    assert_eq!(textos(banco), esperado.1, "{sentido} {gesto} ({feito:?})");
}

#[test]
fn um_app_sozinho_desfaz_tudo_refaz_tudo_e_desfaz_de_novo() {
    em_varias_linhas(60, |semente| {
        let dentro = pasta();
        let mut acaso = Acaso(semente);
        let mut biblioteca = abrir_como(dentro.path(), Autor::tela("primeiro"));
        let mut mundo = mundo(dentro.path(), &mut biblioteca);
        let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
        let comeco = (retratar(&banco), textos(&banco));
        let mut etapas = vec![comeco];
        let mut gestos = Vec::new();
        for _ in 0..60 {
            let antes = retratar(&banco);
            match mexer(&mut biblioteca, &mut acaso, &mut mundo) {
                Ok(gesto) => {
                    etapas.push((retratar(&banco), textos(&banco)));
                    gestos.push(gesto);
                }
                Err((gesto, erro)) => {
                    assert!(!matches!(erro, Erro::Banco(_)), "{gesto}: {erro:?}");
                    assert!(retratar(&banco) == antes, "{gesto} falhou e mudou algo");
                }
            }
            if acaso.ate(6) == 0 && etapas.len() > 1 {
                let volta = 1 + acaso.ate(etapas.len() - 1);
                for passo in 1..=volta {
                    let feito = biblioteca.desfazer().unwrap();
                    let posicao = etapas.len() - 1 - passo;
                    conferir(&banco, &etapas[posicao], "desfazer", gestos[posicao], feito);
                }
                for passo in 1..=volta {
                    let feito = biblioteca.refazer().unwrap();
                    let posicao = etapas.len() - 1 - volta + passo;
                    conferir(
                        &banco,
                        &etapas[posicao],
                        "refazer",
                        gestos[posicao - 1],
                        feito,
                    );
                }
            }
        }
        for _ in 0..2 {
            for posicao in (0..gestos.len()).rev() {
                let resposta = biblioteca.desfazer();
                assert!(
                    resposta.is_ok(),
                    "desfazer {}: {resposta:?}",
                    gestos[posicao]
                );
                assert!(
                    (retratar(&banco), textos(&banco)) == etapas[posicao],
                    "desfazer {}",
                    gestos[posicao]
                );
            }
            for posicao in 0..gestos.len() {
                let resposta = biblioteca.refazer();
                assert!(
                    resposta.is_ok(),
                    "refazer {}: {resposta:?}",
                    gestos[posicao]
                );
                assert!(
                    (retratar(&banco), textos(&banco)) == etapas[posicao + 1],
                    "refazer {}",
                    gestos[posicao]
                );
            }
        }
        drop((biblioteca, banco));
        let problemas = problemas(dentro.path());
        assert!(problemas.is_empty(), "{problemas:?}");
    });
}

#[test]
fn desfazer_entre_dois_apps_nao_muda_um_valor_que_so_o_outro_escreveu() {
    let faltas = std::sync::Mutex::new(BTreeMap::<String, usize>::new());
    let feitos = std::sync::atomic::AtomicUsize::new(0);
    em_varias_linhas(120, |semente| {
        let dentro = pasta();
        let mut acaso = Acaso(semente);
        let mut apps = [
            abrir_como(dentro.path(), Autor::tela("primeiro")),
            abrir_como(dentro.path(), Autor::tela("segundo")),
        ];
        let mut mundo = mundo(dentro.path(), &mut apps[0]);
        let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
        let mut escritos = [
            BTreeMap::<Chave, Vec<Option<Value>>>::new(),
            BTreeMap::new(),
        ];
        let mut antes = retratar(&banco);
        for (chave, valor) in &antes {
            escritos[0].insert(chave.clone(), vec![Some(valor.clone())]);
        }
        for _ in 0..80 {
            let vez = acaso.ate(2);
            let volta = match acaso.ate(5) {
                0 => Some(("desfazer", apps[vez].desfazer())),
                1 => Some(("refazer", apps[vez].refazer())),
                _ => {
                    let _ = mexer(&mut apps[vez], &mut acaso, &mut mundo);
                    None
                }
            };
            let depois = retratar(&banco);
            let mudou = diferentes(&antes, &depois);
            let do_outro: BTreeSet<_> = mudou
                .iter()
                .filter(|chave| {
                    let atual = antes.get(chave).cloned();
                    let escreveu = |app: usize| {
                        escritos[app]
                            .get(chave)
                            .is_some_and(|valores| valores.contains(&atual))
                    };
                    escreveu(1 - vez) && !escreveu(vez)
                })
                .map(|(tabela, _, coluna)| format!("{tabela}.{coluna}"))
                .collect();
            match volta {
                Some((sentido, Ok(gesto))) => {
                    feitos.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    for coluna in do_outro {
                        let falta = format!("{sentido} {gesto:?} mudou {coluna} do outro");
                        *faltas.lock().unwrap().entry(falta).or_default() += 1;
                    }
                }
                Some((sentido, Err(erro))) => {
                    assert!(
                        mudou.is_empty(),
                        "{sentido} falhou com {erro:?} e mudou algo"
                    );
                }
                None => {}
            }
            for chave in mudou {
                let valor = depois.get(&chave).cloned();
                escritos[vez].entry(chave).or_default().push(valor);
            }
            antes = depois;
            for falta in pastas_perdidas(&banco) {
                *faltas.lock().unwrap().entry(falta).or_default() += 1;
            }
        }
        drop((apps, banco));
        let problemas = problemas(dentro.path());
        if !problemas.is_empty() {
            let falta = format!("exame no fim: {problemas:?}");
            *faltas.lock().unwrap().entry(falta).or_default() += 1;
        }
    });
    let faltas = faltas.into_inner().unwrap();
    assert!(faltas.is_empty(), "em {feitos:?} voltas: {faltas:#?}");
}

fn pastas_perdidas(banco: &Connection) -> Vec<String> {
    let perguntas = [
        (
            "pasta viva dentro de pasta na lixeira",
            "SELECT count(*) FROM pasta JOIN pasta AS mae ON mae.id = pasta.mae
             WHERE pasta.lixeira_em IS NULL AND mae.lixeira_em IS NOT NULL",
        ),
        (
            "pastas em ciclo",
            "WITH RECURSIVE alcance (id) AS (
                 SELECT id FROM pasta WHERE mae IS NULL
                 UNION SELECT pasta.id FROM pasta JOIN alcance ON pasta.mae = alcance.id
             )
             SELECT count(*) FROM pasta WHERE id NOT IN (SELECT id FROM alcance)",
        ),
    ];
    perguntas
        .into_iter()
        .filter(|(_, sql)| {
            banco
                .query_row(sql, [], |linha| linha.get::<_, u32>(0))
                .expect("o teste prepara o que precisa")
                > 0
        })
        .map(|(falta, _)| falta.to_owned())
        .collect()
}

#[test]
fn sem_desfazer_nenhuma_pasta_se_perde() {
    em_varias_linhas(60, |semente| {
        let dentro = pasta();
        let mut acaso = Acaso(semente);
        let mut apps = [
            abrir_como(dentro.path(), Autor::tela("primeiro")),
            abrir_como(dentro.path(), Autor::tela("segundo")),
        ];
        let mut mundo = mundo(dentro.path(), &mut apps[0]);
        let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
        for _ in 0..150 {
            let _ = mexer(&mut apps[acaso.ate(2)], &mut acaso, &mut mundo);
            assert_eq!(pastas_perdidas(&banco), [""; 0]);
        }
        drop((apps, banco));
        let problemas = problemas(dentro.path());
        assert!(problemas.is_empty(), "{problemas:?}");
    });
}

#[test]
fn simular_ao_acaso_nao_muda_o_banco_e_responde_como_gravar() {
    em_varias_linhas(60, |semente| {
        let dentro = pasta();
        let mut acaso = Acaso(semente);
        let mut biblioteca = abrir_como(dentro.path(), Autor::tela("primeiro"));
        let mut simulada =
            abrir_como(dentro.path(), Autor::tela("primeiro")).com_efeito(Efeito::Simular);
        let mut mundo = mundo(dentro.path(), &mut biblioteca);
        let presos: Vec<ItemId> = biblioteca
            .registrar(&mundo.conteudos)
            .unwrap()
            .into_iter()
            .map(rookery_store::Guardado::item)
            .collect();
        assert_eq!(presos.len(), mundo.conteudos.len());
        let banco = Connection::open(dentro.path().join("rookery.db")).unwrap();
        let contar = || -> i64 {
            banco
                .query_row(
                    "SELECT (SELECT count(*) FROM operacao) * 1000000
                          + (SELECT count(*) FROM mudanca) * 1000
                          + (SELECT sum(desfeita) FROM operacao)",
                    [],
                    |linha| linha.get(0),
                )
                .unwrap()
        };
        for _ in 0..60 {
            let antes = (retratar(&banco), textos(&banco), contar());
            let (plano, feito) = match acaso.ate(8) {
                0 => (
                    simulada.desfazer().map_err(|erro| erro.to_string()),
                    biblioteca.desfazer().map_err(|erro| erro.to_string()),
                ),
                1 => {
                    let plano = simulada.refazer().map_err(|erro| erro.to_string());
                    assert!((retratar(&banco), textos(&banco), contar()) == antes);
                    (plano, biblioteca.refazer().map_err(|erro| erro.to_string()))
                }
                2 => {
                    let plano = simulada.esvaziar_lixeira(Duration::ZERO);
                    assert!((retratar(&banco), textos(&banco), contar()) == antes);
                    let feito = biblioteca.esvaziar_lixeira(Duration::ZERO);
                    assert_eq!(plano.unwrap(), feito.unwrap());
                    continue;
                }
                _ => {
                    let mut copia = Acaso(acaso.0);
                    let (pastas, consultas) = (mundo.pastas.len(), mundo.consultas.len());
                    let plano = mexer(&mut simulada, &mut copia, &mut mundo);
                    mundo.pastas.truncate(pastas);
                    mundo.consultas.truncate(consultas);
                    assert!((retratar(&banco), textos(&banco), contar()) == antes);
                    let feito = mexer(&mut biblioteca, &mut acaso, &mut mundo);
                    if matches!(feito, Err((_, Erro::OriginalSumiu))) {
                        continue;
                    }
                    assert_eq!(
                        plano.map_err(|(gesto, erro)| format!("{gesto}: {erro}")),
                        feito.map_err(|(gesto, erro)| format!("{gesto}: {erro}"))
                    );
                    continue;
                }
            };
            assert_eq!(plano, feito);
        }
    });
}
