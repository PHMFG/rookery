#[path = "../examples/album.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod album;
#[path = "../examples/comecar.rs"]
#[expect(dead_code, reason = "o teste abre a janela sem passar pelo main")]
mod comecar;

use gpui::TestAppContext;
use image::{Rgb, RgbImage};
use rookery::store::{Consulta, Leitor};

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
