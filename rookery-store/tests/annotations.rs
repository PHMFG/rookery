mod common;

use std::fs;
use std::time::Duration;

use common::{abrir, abrir_como, guardar_texto, imagem, pasta};
use rookery_store::{
    Anotacao, Autor, Biblioteca, Consulta, Erro, Gesto, ItemId, Ponto, Regra, Rigor, examinar,
};
use rusqlite::Connection;

fn ponto(x: f32, y: f32) -> Ponto {
    Ponto::novo(x, y).expect("o ponto cai na imagem")
}

fn anotacoes(biblioteca: &Biblioteca, item: ItemId) -> Vec<Anotacao> {
    biblioteca
        .leitor()
        .and_then(|leitor| leitor.anotacoes(item))
        .expect("a biblioteca abre")
}

fn achar(biblioteca: &Biblioteca, texto: &str) -> Vec<ItemId> {
    biblioteca
        .leitor()
        .and_then(|leitor| {
            leitor.identificadores(&Consulta::default().com(Regra::Texto(texto.to_owned())))
        })
        .expect("a biblioteca abre")
}

#[test]
fn cada_mudanca_na_anotacao_volta_com_um_desfazer() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let mut etapas = vec![anotacoes(&biblioteca, item)];
    let id = biblioteca
        .criar_anotacao(item, ponto(0.25, 0.75), "trocar a cor")
        .unwrap();
    etapas.push(anotacoes(&biblioteca, item));
    biblioteca.mudar_anotacao(id, "trocar o fundo").unwrap();
    etapas.push(anotacoes(&biblioteca, item));
    biblioteca.mover_anotacao(id, ponto(1.0, 0.0)).unwrap();
    etapas.push(anotacoes(&biblioteca, item));
    biblioteca.apagar_anotacao(id).unwrap();
    etapas.push(anotacoes(&biblioteca, item));

    assert_eq!(etapas[1][0].ponto, ponto(0.25, 0.75));
    assert_eq!(etapas[2][0].texto, "trocar o fundo");
    assert_eq!(etapas[3][0].ponto, ponto(1.0, 0.0));
    assert_eq!(etapas[4], []);
    let gestos = [
        Gesto::ApagarAnotacao,
        Gesto::MudarAnotacao,
        Gesto::MudarAnotacao,
        Gesto::CriarAnotacao,
    ];
    for (gesto, etapa) in gestos.iter().zip(etapas.iter().rev().skip(1)) {
        assert_eq!(biblioteca.desfazer().unwrap(), *gesto);
        assert_eq!(anotacoes(&biblioteca, item), *etapa);
    }
    for (gesto, etapa) in gestos.iter().rev().zip(&etapas[1..]) {
        assert_eq!(biblioteca.refazer().unwrap(), *gesto);
        assert_eq!(anotacoes(&biblioteca, item), *etapa);
    }
}

#[test]
fn a_busca_encontra_a_palavra_escrita_na_anotacao() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "foto azul.txt", "um");
    guardar_texto(&mut biblioteca, "outra.txt", "dois");
    let id = biblioteca
        .criar_anotacao(item, ponto(0.1, 0.1), "Pássaro no galho\ncom sombra")
        .unwrap();
    for escrito in ["passaro", "PÁSSARO", "ssar", "ga", "sombra", "azul galho"] {
        assert_eq!(achar(&biblioteca, escrito), [item], "{escrito}");
    }
    assert_eq!(achar(&biblioteca, "gato"), []);
    let nao = Consulta::default().com(Regra::Nao(Box::new(Regra::Texto("galho".into()))));
    assert_eq!(biblioteca.leitor().unwrap().contar(&nao).unwrap(), 1);

    biblioteca.renomear(item, "foto verde.txt").unwrap();
    biblioteca.refazer_busca().unwrap();
    assert_eq!(achar(&biblioteca, "verde sombra"), [item]);
    biblioteca.mudar_anotacao(id, "gato").unwrap();
    assert_eq!(achar(&biblioteca, "passaro"), []);
    assert_eq!(achar(&biblioteca, "gato"), [item]);
    biblioteca.desfazer().unwrap();
    assert_eq!(achar(&biblioteca, "passaro"), [item]);
    biblioteca.apagar_anotacao(id).unwrap();
    assert_eq!(achar(&biblioteca, "passaro"), []);
}

#[test]
fn anotar_nao_muda_o_arquivo_original() {
    let (dentro, fora) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let foto = imagem(fora.path(), "foto.png", [10, 90, 160]);
    let antes = fs::read(&foto).unwrap();
    let item = biblioteca.guardar(&foto).unwrap().item();
    let id = biblioteca
        .criar_anotacao(item, ponto(0.5, 0.5), "aqui")
        .unwrap();
    biblioteca.mover_anotacao(id, ponto(0.6, 0.5)).unwrap();
    let ficha = biblioteca.leitor().unwrap().ficha(item).unwrap();
    assert_eq!(fs::read(&ficha.original).unwrap(), antes);
    assert_eq!((ficha.versoes, ficha.anotacoes.len()), (0, 1));
    drop(biblioteca);
    let exame = examinar(dentro.path(), Rigor::Completo, &|_, _| {}).unwrap();
    assert!(exame.tudo_bem(), "{:?}", exame.problemas);
}

#[test]
fn anotacao_vazia_ou_que_nao_existe_e_recusada() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "a.txt", "um");
    let id = biblioteca
        .criar_anotacao(item, ponto(0.5, 0.5), "aqui")
        .unwrap();
    assert!(matches!(
        biblioteca.criar_anotacao(item, ponto(0.5, 0.5), " \n"),
        Err(Erro::AnotacaoVazia)
    ));
    assert!(matches!(
        biblioteca.mudar_anotacao(id, ""),
        Err(Erro::AnotacaoVazia)
    ));
    biblioteca.apagar_anotacao(id).unwrap();
    for resposta in [
        biblioteca.mudar_anotacao(id, "de novo"),
        biblioteca.mover_anotacao(id, ponto(0.0, 0.0)),
        biblioteca.apagar_anotacao(id),
    ] {
        assert!(matches!(resposta, Err(Erro::AnotacaoInexistente)));
    }
}

#[test]
fn dois_apps_mexem_na_mesma_anotacao_sem_perder_o_do_outro() {
    let dentro = pasta();
    let mut um = abrir_como(dentro.path(), Autor::tela("um"));
    let mut dois = abrir_como(dentro.path(), Autor::tela("dois"));
    let item = guardar_texto(&mut um, "a.txt", "um");
    let id = um.criar_anotacao(item, ponto(0.5, 0.5), "antes").unwrap();
    um.mudar_anotacao(id, "depois").unwrap();
    dois.mover_anotacao(id, ponto(0.9, 0.9)).unwrap();
    assert_eq!(um.desfazer().unwrap(), Gesto::MudarAnotacao);
    let lidas = anotacoes(&um, item);
    assert_eq!(
        (lidas[0].texto.as_str(), lidas[0].ponto),
        ("antes", ponto(0.9, 0.9))
    );
    assert!(matches!(um.desfazer(), Err(Erro::MudouDepois)));
    assert_eq!(anotacoes(&um, item), lidas);
}

#[test]
fn juntar_repetidos_leva_as_anotacoes() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let fica = guardar_texto(&mut biblioteca, "a.txt", "igual");
    let sai = guardar_texto(&mut biblioteca, "b.txt", "igual");
    for item in [fica, sai] {
        biblioteca
            .criar_anotacao(item, ponto(0.5, 0.5), "nos dois")
            .unwrap();
    }
    biblioteca
        .criar_anotacao(sai, ponto(0.2, 0.3), "só no segundo")
        .unwrap();
    let antes = (anotacoes(&biblioteca, fica), anotacoes(&biblioteca, sai));
    biblioteca.juntar(fica, &[sai]).unwrap();
    let juntas: Vec<_> = anotacoes(&biblioteca, fica)
        .into_iter()
        .map(|anotacao| (anotacao.texto, anotacao.ponto))
        .collect();
    assert_eq!(
        juntas,
        [
            ("nos dois".to_owned(), ponto(0.5, 0.5)),
            ("só no segundo".to_owned(), ponto(0.2, 0.3))
        ]
    );
    assert_eq!(achar(&biblioteca, "segundo"), [fica]);
    biblioteca.desfazer().unwrap();
    assert_eq!(
        (anotacoes(&biblioteca, fica), anotacoes(&biblioteca, sai)),
        antes
    );
}

#[test]
fn refazer_nao_junta_por_cima_da_anotacao_de_outro_app() {
    let dentro = pasta();
    let mut um = abrir_como(dentro.path(), Autor::tela("um"));
    let mut dois = abrir_como(dentro.path(), Autor::tela("dois"));
    let itens = ["a.txt", "b.txt"].map(|nome| guardar_texto(&mut um, nome, "igual"));
    um.juntar(itens[0], &itens).unwrap();
    um.desfazer().unwrap();
    dois.criar_anotacao(itens[1], ponto(0.5, 0.5), "do outro app")
        .unwrap();
    assert!(matches!(um.refazer(), Err(Erro::MudouDepois)));
    assert_eq!(anotacoes(&um, itens[1]).len(), 1);
    um.juntar(itens[0], &itens).unwrap();
    assert_eq!(anotacoes(&um, itens[0])[0].texto, "do outro app");
}

#[test]
fn apagar_o_item_de_vez_leva_as_anotacoes() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let [fica, item] = ["um", "dois"].map(|texto| {
        let item = guardar_texto(&mut biblioteca, &format!("{texto}.txt"), texto);
        biblioteca
            .criar_anotacao(item, ponto(0.5, 0.5), texto)
            .unwrap();
        item
    });
    let apagada = biblioteca
        .criar_anotacao(item, ponto(0.1, 0.1), "aqui")
        .unwrap();
    biblioteca.apagar_anotacao(apagada).unwrap();
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    assert_eq!(anotacoes(&biblioteca, item).len(), 1);
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    let gravadas: Vec<String> = Connection::open(dentro.path().join("rookery.db"))
        .unwrap()
        .prepare("SELECT texto FROM anotacao")
        .unwrap()
        .query_map([], |linha| linha.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(gravadas, ["um"]);
    assert_eq!(anotacoes(&biblioteca, fica).len(), 1);
    assert!(matches!(
        biblioteca.criar_anotacao(item, ponto(0.5, 0.5), "aqui"),
        Err(Erro::ItemInexistente)
    ));
    assert!(matches!(biblioteca.desfazer(), Err(Erro::MudouDepois)));
    assert!(matches!(biblioteca.desfazer(), Err(Erro::MudouDepois)));
}
