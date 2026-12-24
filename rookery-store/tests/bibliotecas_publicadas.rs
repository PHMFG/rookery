mod comum;

use std::fs;
use std::path::{Path, PathBuf};

use comum::{abrir, arquivos, guardar_texto, pasta};
use rookery_store::{
    Autor, Avaliacao, Biblioteca, Consulta, Efeito, Leitor, Ponto, Problema, Regra, Rigor,
    consertar, examinar, restaurar,
};
use rusqlite::Connection;

fn publicadas() -> Vec<PathBuf> {
    let guardadas = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testes/bibliotecas");
    let mut pastas: Vec<PathBuf> = fs::read_dir(guardadas)
        .expect("as bibliotecas publicadas estão no repositório")
        .map(|entrada| entrada.expect("a pasta pode ser lida").path())
        .filter(|caminho| caminho.is_dir())
        .collect();
    pastas.sort();
    pastas
}

fn publicadas_no_formato_2() -> Vec<PathBuf> {
    let mut antigas = publicadas();
    antigas.retain(|pasta| pasta.ends_with("v0.1.0") || pasta.ends_with("v0.1.1"));
    assert_eq!(antigas.len(), 2);
    antigas
}

fn copiar(origem: &Path, destino: &Path) {
    for arquivo in arquivos(origem) {
        let novo = destino.join(
            arquivo
                .strip_prefix(origem)
                .expect("o arquivo está dentro da origem"),
        );
        fs::create_dir_all(novo.parent().expect("o arquivo tem pasta")).expect("a pasta nasce");
        fs::copy(&arquivo, novo).expect("o arquivo é copiado");
    }
}

fn em_cada_versao(provar: impl Fn(&Path, Biblioteca)) {
    em_cada_uma(publicadas(), provar);
}

fn em_cada_uma(publicadas: Vec<PathBuf>, provar: impl Fn(&Path, Biblioteca)) {
    assert!(!publicadas.is_empty());
    for origem in publicadas {
        let dentro = pasta();
        copiar(&origem, dentro.path());
        provar(dentro.path(), abrir(dentro.path()));
    }
}

#[test]
fn biblioteca_de_cada_versao_publicada_abre_sem_problema() {
    em_cada_versao(|pasta, biblioteca| {
        drop(biblioteca);
        let exame = examinar(pasta, Rigor::Completo, &|_, _| {}).unwrap();
        assert_eq!(exame.problemas, []);
    });
}

#[test]
fn nada_do_que_a_pessoa_organizou_se_perde_ao_mudar_de_versao() {
    em_cada_versao(|_, biblioteca| {
        let leitor = biblioteca.leitor().unwrap();
        assert_eq!(leitor.quantos().unwrap(), 4);
        let gralha = Consulta::default().com(Regra::Etiqueta("azul".into()));
        let itens = leitor.identificadores(&gralha).unwrap();
        let ficha = leitor.ficha(itens[0]).unwrap();
        assert_eq!(ficha.nome, "gralha.png");
        assert_eq!(ficha.nota, "Vista no alto da araucária");
        assert_eq!(ficha.endereco, "https://exemplo.com/gralha");
        assert_eq!(ficha.avaliacao, Avaliacao::MAIOR);
        assert_eq!(ficha.etiquetas.len(), 2);
        assert_eq!(leitor.pastas().unwrap().len(), 2);
        let salvas = leitor.consultas_salvas().unwrap();
        assert_eq!(salvas[0].nome, "Imagens do Paraná");
        assert_eq!(leitor.contar(&salvas[0].consulta).unwrap(), 3);
        let largura = leitor.dado("exemplar", "largura").unwrap();
        assert_eq!(largura.as_deref(), Some(b"320".as_slice()));
        let entradas = leitor.procurar(&gralha).unwrap();
        assert!(leitor.miniatura(entradas[0].ordem).unwrap().is_some());
    });
}

#[test]
fn fotos_guardadas_por_uma_versao_antiga_entram_na_busca_por_repetidos() {
    em_cada_uma(publicadas_no_formato_2(), |_, mut biblioteca| {
        assert_eq!(biblioteca.preparar_repetidos(&|_, _| {}).unwrap(), 4);
        assert_eq!(biblioteca.preparar_repetidos(&|_, _| {}).unwrap(), 0);
        let leitor = biblioteca.leitor().unwrap();
        assert_eq!(leitor.repetidos().unwrap(), []);
    });
}

#[test]
fn biblioteca_de_versao_antiga_aceita_anotacao_e_guarda_uma_copia_antes() {
    em_cada_uma(publicadas_no_formato_2(), |pasta, mut biblioteca| {
        assert!(pasta.join("copias/rookery-v2.db").is_file());
        let leitor = biblioteca.leitor().unwrap();
        let item = leitor.identificadores(&Consulta::default()).unwrap()[0];
        let meio = Ponto::novo(0.5, 0.5).unwrap();
        biblioteca.criar_anotacao(item, meio, "ninho").unwrap();
        let ninho = Consulta::default().com(Regra::Texto("ninho".into()));
        assert_eq!(leitor.identificadores(&ninho).unwrap(), [item]);
    });
}

#[test]
fn anotacao_de_uma_versao_publicada_continua_no_mesmo_ponto() {
    let mut com_anotacao = publicadas();
    com_anotacao.retain(|pasta| !publicadas_no_formato_2().contains(pasta));
    em_cada_uma(com_anotacao, |_, biblioteca| {
        let leitor = biblioteca.leitor().unwrap();
        let bico = Consulta::default().com(Regra::Texto("bico".into()));
        let itens = leitor.identificadores(&bico).unwrap();
        let anotacoes = leitor.anotacoes(itens[0]).unwrap();
        assert_eq!(anotacoes[0].texto, "O bico é azul");
        assert_eq!(anotacoes[0].ponto, Ponto::novo(0.5, 0.25).unwrap());
    });
}

#[test]
fn biblioteca_de_versao_antiga_continua_aceitando_gravacao() {
    em_cada_versao(|_, mut biblioteca| {
        let item = guardar_texto(&mut biblioteca, "novo.txt", "novo");
        biblioteca.etiquetar(&[item], &["Paraná"]).unwrap();
        biblioteca.desfazer().unwrap();
        let leitor = biblioteca.leitor().unwrap();
        assert!(leitor.ficha(item).unwrap().etiquetas.is_empty());
        assert_eq!(leitor.quantos().unwrap(), 5);
    });
}

fn esvaziada_como_outra(banco: &Path) {
    Connection::open(banco)
        .and_then(|conexao| {
            conexao.execute_batch(
                "PRAGMA foreign_keys = OFF;
                 DELETE FROM item_pasta; DELETE FROM item_etiqueta; DELETE FROM item;
                 DELETE FROM pasta; DELETE FROM etiqueta; DELETE FROM consulta_salva;
                 DELETE FROM dado; DELETE FROM conteudo;
                 UPDATE biblioteca SET id = randomblob(16);",
            )
        })
        .expect("o teste prepara o que precisa");
}

fn copias_do_formato_2(raiz: &Path) -> Vec<PathBuf> {
    let mut copias = arquivos(&raiz.join("copias"));
    copias.retain(|copia| copia.to_string_lossy().contains("rookery-v2"));
    copias
}

#[test]
fn copia_de_antes_de_atualizar_nunca_e_trocada_por_outra() {
    for publicada in publicadas_no_formato_2() {
        let dentro = pasta();
        let raiz = dentro.path();
        copiar(&publicada, raiz);
        let velha = raiz.join("velha.db");
        fs::copy(raiz.join("rookery.db"), &velha).unwrap();
        esvaziada_como_outra(&velha);
        drop(abrir(raiz));
        let primeira = raiz.join("copias/rookery-v2.db");
        let antes = fs::read(&primeira).unwrap();
        for _ in 0..2 {
            restaurar(raiz, &velha, Efeito::Gravar, &|_, _| {}).unwrap();
            drop(abrir(raiz));
        }
        assert!(fs::read(&primeira).unwrap() == antes, "a cópia foi trocada");
        assert!(copias_do_formato_2(raiz).len() > 1, "a nova não foi feita");
    }
}

#[test]
fn versao_antiga_que_recomecou_vazia_volta_a_copia_com_conteudo() {
    for publicada in publicadas_no_formato_2() {
        let dentro = pasta();
        let raiz = dentro.path();
        copiar(&publicada, raiz);
        let pastas = |raiz: &Path| Leitor::abrir(raiz).and_then(|leitor| leitor.pastas());
        let antiga = raiz.join("rookery.db");
        let guardada = raiz.join("copias/dia-2026-11-30.db");
        fs::create_dir_all(raiz.join("copias")).unwrap();
        fs::copy(&antiga, &guardada).unwrap();
        esvaziada_como_outra(&antiga);
        let exame = examinar(raiz, Rigor::Completo, &|_, _| {}).unwrap();
        assert!(
            exame
                .problemas
                .contains(&Problema::FormatoAntigo { versao: 2 })
        );
        assert_eq!(exame.problemas.len(), 2, "{:?}", exame.problemas);
        consertar(raiz, Autor::manutencao("teste"), Efeito::Gravar, &|_, _| {}).unwrap();
        assert!(!pastas(raiz).unwrap().is_empty());
        let depois = examinar(raiz, Rigor::Completo, &|_, _| {}).unwrap();
        assert!(depois.tudo_bem(), "{:?}", depois.problemas);
    }
}
