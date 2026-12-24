mod common;

use common::{abrir, guardar_texto, imagem, pasta};
use rookery_store::{
    Avaliacao, Biblioteca, Consulta, ItemId, Juncao, Lugar, Ordenacao, Regra, Tipo,
};

fn achar(biblioteca: &Biblioteca, regras: &[Regra]) -> Vec<ItemId> {
    let consulta = Consulta {
        regras: regras.to_vec(),
        ordenacao: Ordenacao::MaisAntigos,
        ..Consulta::default()
    };
    let leitor = biblioteca.leitor().expect("o teste prepara o que precisa");
    let achados = leitor
        .identificadores(&consulta)
        .expect("o teste prepara o que precisa");
    assert_eq!(
        leitor
            .contar(&consulta)
            .expect("o teste prepara o que precisa"),
        achados.len()
    );
    assert_eq!(
        leitor
            .procurar(&consulta)
            .expect("o teste prepara o que precisa")
            .len(),
        achados.len()
    );
    achados
}

fn por_texto(biblioteca: &Biblioteca, texto: &str) -> Vec<ItemId> {
    achar(biblioteca, &[Regra::Texto(texto.into())])
}

#[test]
fn texto_encontra_nome_etiqueta_e_nota_sem_ligar_para_acento() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let nome = guardar_texto(&mut biblioteca, "Pássaro azul.txt", "um");
    let etiqueta = guardar_texto(&mut biblioteca, "b.txt", "dois");
    let nota = guardar_texto(&mut biblioteca, "c.txt", "três");
    biblioteca.etiquetar(&[etiqueta], &["PÁSSARO"]).unwrap();
    biblioteca.anotar(nota, "vi um passaro hoje").unwrap();
    assert_eq!(por_texto(&biblioteca, "passaro"), [nome, etiqueta, nota]);
    assert_eq!(por_texto(&biblioteca, "PÁSSARO"), [nome, etiqueta, nota]);
    assert_eq!(por_texto(&biblioteca, "ssar"), [nome, etiqueta, nota]);
    assert_eq!(por_texto(&biblioteca, "azul pássaro"), [nome]);
}

#[test]
fn uma_ou_duas_letras_tambem_encontram() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "Pé.txt", "um");
    guardar_texto(&mut biblioteca, "mão.txt", "dois");
    assert_eq!(por_texto(&biblioteca, "pé"), [item]);
    assert_eq!(por_texto(&biblioteca, "p"), [item]);
    assert_eq!(por_texto(&biblioteca, "").len(), 2);
}

#[test]
fn sinais_do_indice_sao_texto_comum() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "50% \"off\" * AND -gato.txt", "um");
    for procurado in ["\"off\"", "50%", "* AND", "-gato", "off\""] {
        assert_eq!(por_texto(&biblioteca, procurado), [item], "{procurado}");
    }
    assert!(por_texto(&biblioteca, "nome:gato OR").is_empty());
}

#[test]
fn texto_acompanha_renomear_e_tirar_etiqueta() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = guardar_texto(&mut biblioteca, "gato.txt", "um");
    biblioteca.etiquetar(&[item], &["felino"]).unwrap();
    biblioteca.renomear(item, "cachorro.txt").unwrap();
    biblioteca.tirar_etiqueta(&[item], "Felino").unwrap();
    assert!(por_texto(&biblioteca, "gato").is_empty());
    assert!(por_texto(&biblioteca, "felino").is_empty());
    assert_eq!(por_texto(&biblioteca, "cachorro"), [item]);
    biblioteca.desfazer().unwrap();
    biblioteca.desfazer().unwrap();
    assert_eq!(por_texto(&biblioteca, "gato felino"), [item]);
}

#[test]
fn filtros_se_combinam_com_todas_ou_qualquer_regra() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let nota = guardar_texto(&mut biblioteca, "nota.txt", "um");
    let filme = guardar_texto(&mut biblioteca, "filme.MP4", "dois dois");
    let solto = guardar_texto(&mut biblioteca, "solto.bin", "três três três");
    biblioteca.etiquetar(&[nota, filme], &["casa"]).unwrap();
    biblioteca.avaliar(&[filme], Avaliacao::MAIOR).unwrap();
    let mae = biblioteca.criar_pasta("Mãe", None).unwrap();
    let filha = biblioteca.criar_pasta("Filha", Some(mae)).unwrap();
    biblioteca.por_na_pasta(&[filme], filha).unwrap();
    let casos: [(Regra, Vec<ItemId>); 10] = [
        (Regra::Tipo(Tipo::Video), vec![filme]),
        (Regra::Formato(".mp4".into()), vec![filme]),
        (Regra::Etiqueta("CASA".into()), vec![nota, filme]),
        (Regra::SemEtiqueta, vec![solto]),
        (Regra::Pasta(mae), vec![filme]),
        (Regra::SemPasta, vec![nota, solto]),
        (Regra::AvaliacaoMinima(Avaliacao::MAIOR), vec![filme]),
        (Regra::BytesDesde(9), vec![filme, solto]),
        (Regra::BytesAte(2), vec![nota]),
        (
            Regra::Nao(Box::new(Regra::Etiqueta("casa".into()))),
            vec![solto],
        ),
    ];
    for (regra, esperados) in casos {
        assert_eq!(
            achar(&biblioteca, std::slice::from_ref(&regra)),
            esperados,
            "{regra:?}"
        );
    }
    let duas = [Regra::Etiqueta("casa".into()), Regra::Tipo(Tipo::Video)];
    assert_eq!(achar(&biblioteca, &duas), [filme]);
    let qualquer = Consulta {
        regras: duas.to_vec(),
        juncao: Juncao::Qualquer,
        ..Consulta::default()
    };
    assert_eq!(biblioteca.leitor().unwrap().contar(&qualquer).unwrap(), 2);
}

#[test]
fn perto_de_azul_traz_os_azuis_e_deixa_os_vermelhos() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let mut guardar = |nome: &str, cor| {
        biblioteca
            .guardar(&imagem(fora.path(), nome, cor))
            .unwrap()
            .item()
    };
    let azul = guardar("azul.png", [30, 60, 220]);
    let marinho = guardar("marinho.png", [20, 40, 150]);
    guardar("vermelho.png", [220, 30, 30]);
    guardar("cinza.png", [128, 128, 128]);
    assert_eq!(
        achar(&biblioteca, &[Regra::PertoDaCor([25, 50, 200])]),
        [azul, marinho]
    );
}

#[test]
fn lixeira_e_biblioteca_nao_se_misturam() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let fica = guardar_texto(&mut biblioteca, "gato um.txt", "um");
    let sai = guardar_texto(&mut biblioteca, "gato dois.txt", "dois");
    biblioteca.mandar_para_lixeira(&[sai]).unwrap();
    let consulta = Consulta::default().com(Regra::Texto("gato".into()));
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(leitor.identificadores(&consulta).unwrap(), [fica]);
    let lixeira = Consulta {
        lugar: Lugar::Lixeira,
        ..consulta
    };
    assert_eq!(leitor.identificadores(&lixeira).unwrap(), [sai]);
}

#[test]
fn cada_ordem_muda_a_lista() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let b = guardar_texto(&mut biblioteca, "b.txt", "um dois três");
    let a = guardar_texto(&mut biblioteca, "A.txt", "um");
    let c = guardar_texto(&mut biblioteca, "c.txt", "um dois");
    biblioteca.avaliar(&[c], Avaliacao::MAIOR).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    for (ordenacao, esperados) in [
        (Ordenacao::MaisNovos, [c, a, b]),
        (Ordenacao::MaisAntigos, [b, a, c]),
        (Ordenacao::Nome, [a, b, c]),
        (Ordenacao::Maiores, [b, c, a]),
        (Ordenacao::MelhorAvaliados, [c, a, b]),
    ] {
        let consulta = Consulta {
            ordenacao,
            ..Consulta::default()
        };
        assert_eq!(
            leitor.identificadores(&consulta).unwrap(),
            esperados,
            "{ordenacao:?}"
        );
    }
}
