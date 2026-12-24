mod common;

use std::time::Duration;

use common::{abrir, guardar_texto, imagem, pasta};
use rookery_store::{Consulta, Entrada, Ordem, Ordenacao, Regra};

fn ordens(entradas: &[Entrada]) -> impl Iterator<Item = Ordem> {
    entradas.iter().map(|entrada| entrada.ordem)
}

#[test]
fn nome_e_formato_seguem_a_ordem_da_lista() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    for (nome, conteudo) in [
        ("céu.txt", "um"),
        ("ação.md", "dois"),
        ("sem formato", "três"),
    ] {
        guardar_texto(&mut biblioteca, nome, conteudo);
    }
    let fora = pasta();
    let foto = imagem(fora.path(), "gralha azul.png", [1, 2, 3]);
    biblioteca.guardar(&foto).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    for ordenacao in [Ordenacao::Nome, Ordenacao::MaisNovos, Ordenacao::Maiores] {
        let consulta = Consulta {
            ordenacao,
            ..Consulta::default()
        };
        let (entradas, nomes) = leitor.procurar_com_nomes(&consulta).unwrap();
        assert_eq!(entradas, leitor.procurar(&consulta).unwrap());
        assert_eq!(nomes, leitor.nomes(ordens(&entradas)).unwrap());
        assert_eq!(nomes.quantos(), 4);
        for (indice, entrada) in entradas.iter().enumerate() {
            let item = leitor.identificador(entrada.ordem).unwrap();
            let ficha = leitor.ficha(item).unwrap();
            assert_eq!(nomes.nome(indice), ficha.nome);
            assert_eq!(nomes.formato(indice), ficha.formato);
        }
    }
}

#[test]
fn so_vem_o_nome_do_que_a_pesquisa_acha() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "gato.txt", "um");
    guardar_texto(&mut biblioteca, "rua.txt", "dois");
    let gatos = Consulta::default().com(Regra::Texto("gato".into()));
    let leitor = biblioteca.leitor().unwrap();
    let (entradas, nomes) = leitor.procurar_com_nomes(&gatos).unwrap();
    assert_eq!((entradas.len(), nomes.quantos()), (1, 1));
    assert_eq!(nomes.nome(0), "gato.txt");
}

#[test]
fn item_apagado_entre_as_duas_leituras_nao_tira_os_outros_do_lugar() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    let some = guardar_texto(&mut biblioteca, "b.txt", "dois");
    guardar_texto(&mut biblioteca, "c.txt", "três");
    let leitor = biblioteca.leitor().unwrap();
    let mais_antigos = Consulta {
        ordenacao: Ordenacao::MaisAntigos,
        ..Consulta::default()
    };
    let entradas = leitor.procurar(&mais_antigos).unwrap();
    biblioteca.mandar_para_lixeira(&[some]).unwrap();
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    let nomes = leitor.nomes(ordens(&entradas)).unwrap();
    let lidos: Vec<&str> = (0..nomes.quantos()).map(|onde| nomes.nome(onde)).collect();
    assert_eq!(lidos, ["a.txt", "", "c.txt"]);
    assert_eq!(nomes.formato(1), "");
}

#[test]
fn indice_fora_da_lista_nao_tem_nome() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    guardar_texto(&mut biblioteca, "a.txt", "um");
    let (_, nomes) = biblioteca
        .leitor()
        .unwrap()
        .procurar_com_nomes(&Consulta::default())
        .unwrap();
    assert_eq!((nomes.nome(1), nomes.formato(1)), ("", ""));
    assert_eq!((nomes.nome(usize::MAX), nomes.formato(9)), ("", ""));
}
