#[path = "../examples/album.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod album;
#[path = "../examples/comecar.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod comecar;

use gpui::TestAppContext;
use image::{Rgb, RgbImage};
use rookery::store::{Autor, Biblioteca, Consulta, Leitor};

#[gpui::test]
fn o_exemplo_de_comecar_abre_uma_janela(cx: &mut TestAppContext) {
    cx.update(comecar::abrir);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
}

#[gpui::test]
fn o_exemplo_completo_guarda_as_fotos_uma_vez_so(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (biblioteca, fotos) = (pasta.path().join("biblioteca"), pasta.path().join("fotos"));
    std::fs::create_dir(&fotos).expect("a pasta temporária aceita escrita");
    for (nome, cor) in [("gralha", [58, 95, 138]), ("pega", [176, 138, 60])] {
        RgbImage::from_pixel(64, 48, Rgb(cor))
            .save(fotos.join(format!("{nome}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    cx.executor().allow_parking();
    for janelas in 1..=2 {
        cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), janelas);
        let guardadas = Leitor::abrir(&biblioteca)
            .and_then(|leitor| leitor.contar(&Consulta::default()))
            .expect("o exemplo criou a biblioteca");
        assert_eq!(guardadas, 2);
    }
}

#[gpui::test]
fn o_exemplo_completo_nao_guarda_de_novo_o_que_esta_na_lixeira(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (biblioteca, fotos) = (pasta.path().join("biblioteca"), pasta.path().join("fotos"));
    std::fs::create_dir(&fotos).expect("a pasta temporária aceita escrita");
    RgbImage::from_pixel(64, 48, Rgb([58, 95, 138]))
        .save(fotos.join("gralha.png"))
        .expect("a pasta temporária aceita escrita");
    cx.executor().allow_parking();
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
    cx.run_until_parked();
    let itens = Leitor::abrir(&biblioteca)
        .and_then(|leitor| leitor.identificadores(&Consulta::default()))
        .expect("o exemplo criou a biblioteca");
    Biblioteca::abrir(&biblioteca, Autor::tela("album"))
        .and_then(|mut biblioteca| biblioteca.mandar_para_lixeira(&itens))
        .expect("a foto vai para a lixeira");
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
    cx.run_until_parked();
    let resumo = Leitor::abrir(&biblioteca)
        .and_then(|leitor| leitor.resumo())
        .expect("a biblioteca abre");
    assert_eq!((resumo.itens, resumo.na_lixeira), (0, 1));
}

#[gpui::test]
fn o_exemplo_completo_nao_guarda_as_fotos_em_uma_biblioteca_que_ja_existe(cx: &mut TestAppContext) {
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let (biblioteca, fotos) = (pasta.path().join("biblioteca"), pasta.path().join("fotos"));
    std::fs::create_dir(&fotos).expect("a pasta temporária aceita escrita");
    RgbImage::from_pixel(64, 48, Rgb([58, 95, 138]))
        .save(fotos.join("gralha.png"))
        .expect("a pasta temporária aceita escrita");
    drop(
        Biblioteca::abrir_ou_criar(&biblioteca, Autor::tela("outro"))
            .expect("a biblioteca é criada"),
    );
    cx.executor().allow_parking();
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
    cx.run_until_parked();
    let guardadas = Leitor::abrir(&biblioteca)
        .and_then(|leitor| leitor.quantos())
        .expect("a biblioteca abre");
    assert_eq!(guardadas, 0);
}
