#[path = "../examples/album.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod album;
#[path = "../examples/start.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod start;

use gpui::TestAppContext;
use image::{Rgb, RgbImage};
use rookery::store::{Author, Library, Query, Reader};

#[gpui::test]
fn o_exemplo_de_comecar_abre_uma_janela(cx: &mut TestAppContext) {
    cx.update(start::abrir);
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
        let guardadas = Reader::open(&biblioteca)
            .and_then(|leitor| leitor.count(&Query::default()))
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
    let itens = Reader::open(&biblioteca)
        .and_then(|leitor| leitor.item_ids(&Query::default()))
        .expect("o exemplo criou a biblioteca");
    Library::open(&biblioteca, Author::screen("album"))
        .and_then(|mut biblioteca| biblioteca.move_to_trash(&itens))
        .expect("a foto vai para a lixeira");
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
    cx.run_until_parked();
    let resumo = Reader::open(&biblioteca)
        .and_then(|leitor| leitor.summary())
        .expect("a biblioteca abre");
    assert_eq!((resumo.items, resumo.trashed), (0, 1));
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
        Library::open_or_create(&biblioteca, Author::screen("outro"))
            .expect("a biblioteca é criada"),
    );
    cx.executor().allow_parking();
    cx.update(|cx| album::abrir(biblioteca.clone(), fotos.clone(), cx));
    cx.run_until_parked();
    let guardadas = Reader::open(&biblioteca)
        .and_then(|leitor| leitor.total())
        .expect("a biblioteca abre");
    assert_eq!(guardadas, 0);
}
