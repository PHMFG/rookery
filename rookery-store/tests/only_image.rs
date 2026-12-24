mod common;

use std::fs;
use std::path::Path;

use common::{abrir, arquivos, imagem, pasta};
use rookery_store::{
    Autor, Conserto, Efeito, LADO_DA_MINIATURA, Rigor, consertar, examinar, restaurar,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn conserto(raiz: &Path) -> Conserto {
    consertar(raiz, Autor::manutencao("teste"), Efeito::Gravar, &|_, _| {})
        .expect("o conserto termina")
}

fn guardar_foto(raiz: &Path) {
    let fora = pasta();
    abrir(raiz)
        .guardar(&imagem(fora.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa");
}

fn com_foto() -> TempDir {
    let dentro = pasta();
    guardar_foto(dentro.path());
    dentro
}

fn banco_ilegivel(raiz: &Path) {
    fs::write(raiz.join("rookery.db"), [3; 60_000]).expect("o teste prepara o que precisa");
}

fn sem_originais(raiz: &Path) {
    fs::remove_dir_all(raiz.join("originais")).expect("o teste prepara o que precisa");
}

fn nas_miniaturas(raiz: &Path, sql: &str) -> usize {
    Connection::open(raiz.join("miniaturas.db"))
        .and_then(|conexao| conexao.execute(sql, []))
        .expect("as miniaturas aceitam a mudança")
}

fn imagens_nas_copias(raiz: &Path) -> usize {
    arquivos(&raiz.join("copias"))
        .iter()
        .filter(|caminho| {
            image::image_dimensions(caminho).is_ok_and(|(l, _)| l == LADO_DA_MINIATURA)
        })
        .count()
}

#[test]
fn miniatura_de_foto_sem_original_fica_guardada_como_imagem() {
    for com_copia_de_antes in [false, true] {
        let dentro = pasta();
        let raiz = dentro.path();
        if com_copia_de_antes {
            let mut biblioteca = abrir(raiz);
            biblioteca.criar_pasta("Viagem", None).unwrap();
            biblioteca.copiar_o_dia().unwrap();
        }
        guardar_foto(raiz);
        sem_originais(raiz);
        banco_ilegivel(raiz);
        conserto(raiz);
        assert_eq!(imagens_nas_copias(raiz), 1, "{com_copia_de_antes}");
        assert!(
            examinar(raiz, Rigor::Completo, &|_, _| {})
                .unwrap()
                .tudo_bem()
        );
        conserto(raiz);
        assert_eq!(imagens_nas_copias(raiz), 1, "o segundo conserto apagou");
    }
}

#[test]
fn conserto_depois_de_voltar_a_uma_copia_antiga_tambem_guarda() {
    let dentro = pasta();
    let raiz = dentro.path();
    let copia = abrir(raiz).copiar_o_dia().unwrap().unwrap();
    guardar_foto(raiz);
    sem_originais(raiz);
    restaurar(raiz, &copia, Efeito::Gravar, &|_, _| {}).unwrap();
    conserto(raiz);
    assert_eq!(imagens_nas_copias(raiz), 1);
}

#[test]
fn miniatura_sem_dono_em_um_banco_que_nunca_voltou_e_limpa() {
    let dentro = com_foto();
    let raiz = dentro.path();
    let solta = "INSERT INTO miniatura (impressao, dados)
                 SELECT zeroblob(32), dados FROM miniatura";
    assert_eq!(nas_miniaturas(raiz, solta), 1);
    conserto(raiz);
    assert_eq!(imagens_nas_copias(raiz), 0);
    let sobrou = "DELETE FROM miniatura WHERE impressao = zeroblob(32)";
    assert_eq!(nas_miniaturas(raiz, sobrou), 0);
}

#[test]
fn foto_recuperada_fica_com_a_miniatura_que_ja_tinha() {
    let dentro = com_foto();
    let raiz = dentro.path();
    nas_miniaturas(raiz, "UPDATE miniatura SET dados = x'0102'");
    banco_ilegivel(raiz);
    conserto(raiz);
    assert_eq!(imagens_nas_copias(raiz), 0);
    let marcada = "DELETE FROM miniatura WHERE dados = x'0102'";
    assert_eq!(nas_miniaturas(raiz, marcada), 1);
}
