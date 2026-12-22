use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use rookery_store::{Acao, Biblioteca, Erro, Guardado, LADO_DA_MINIATURA};
use tempfile::TempDir;

fn pasta() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

fn imagem(pasta: &Path, nome: &str, cor: [u8; 3]) -> PathBuf {
    let caminho = pasta.join(nome);
    RgbImage::from_pixel(800, 400, Rgb(cor))
        .save(&caminho)
        .expect("a imagem de teste é gravada");
    caminho
}

fn arquivos(pasta: &Path) -> usize {
    fs::read_dir(pasta).map_or(0, |entradas| {
        entradas
            .map(|entrada| entrada.expect("a pasta pode ser lida").path())
            .map(|caminho| {
                if caminho.is_dir() {
                    arquivos(&caminho)
                } else {
                    1
                }
            })
            .sum()
    })
}

#[test]
fn original_fica_identico_ao_que_entrou() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "gato.PNG", [200, 40, 10]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    let guardado = biblioteca.guardar(&origem, "teste").unwrap();
    let original = biblioteca.original(guardado.item()).unwrap();
    assert_eq!(fs::read(&origem).unwrap(), fs::read(&original).unwrap());
    assert_eq!(original.extension().unwrap(), "png");
}

#[test]
fn conteudo_repetido_nao_ocupa_espaco_de_novo() {
    let (fora, dentro) = (pasta(), pasta());
    let primeira = imagem(fora.path(), "a.png", [1, 2, 3]);
    let segunda = imagem(fora.path(), "b.png", [1, 2, 3]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    assert!(matches!(
        biblioteca.guardar(&primeira, "teste").unwrap(),
        Guardado::Novo(_)
    ));
    assert!(matches!(
        biblioteca.guardar(&segunda, "teste").unwrap(),
        Guardado::Repetido(_)
    ));
    assert_eq!(arquivos(&dentro.path().join("originais")), 1);
    assert_eq!(biblioteca.leitor().unwrap().indice().unwrap().len(), 2);
}

#[test]
fn indice_traz_medidas_e_cor_sem_abrir_a_imagem() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [200, 40, 10]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    biblioteca.guardar(&origem, "teste").unwrap();
    let indice = biblioteca.leitor().unwrap().indice().unwrap();
    assert_eq!((indice[0].largura, indice[0].altura), (800, 400));
    assert_eq!(indice[0].cor, [200, 40, 10]);
}

#[test]
fn miniatura_cabe_no_lado_maximo_e_guarda_a_proporcao() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [9, 9, 9]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    biblioteca.guardar(&origem, "teste").unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.indice().unwrap()[0].ordem;
    let miniatura = image::load_from_memory(&leitor.miniatura(ordem).unwrap().unwrap()).unwrap();
    assert_eq!(
        (miniatura.width(), miniatura.height()),
        (LADO_DA_MINIATURA, LADO_DA_MINIATURA / 2)
    );
}

#[test]
fn miniatura_de_imagem_transparente_continua_transparente() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = fora.path().join("a.png");
    RgbaImage::from_pixel(300, 300, Rgba([255, 0, 0, 0]))
        .save(&origem)
        .unwrap();
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    biblioteca.guardar(&origem, "teste").unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.indice().unwrap()[0].ordem;
    let miniatura = image::load_from_memory(&leitor.miniatura(ordem).unwrap().unwrap()).unwrap();
    assert_eq!(miniatura.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn arquivo_danificado_entra_sem_miniatura() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = fora.path().join("quebrada.jpg");
    fs::write(&origem, b"isto nao e uma imagem").unwrap();
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    biblioteca.guardar(&origem, "teste").unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.indice().unwrap()[0].ordem;
    assert_eq!(leitor.miniatura(ordem).unwrap(), None);
}

#[test]
fn arquivo_que_nao_existe_nao_deixa_rastro() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    let erro = biblioteca
        .guardar(&fora.path().join("sumiu.png"), "teste")
        .unwrap_err();
    assert!(matches!(erro, Erro::Arquivo { .. }));
    assert_eq!(arquivos(&dentro.path().join("originais")), 0);
    assert!(biblioteca.leitor().unwrap().indice().unwrap().is_empty());
}

#[test]
fn item_volta_da_lixeira_com_o_original() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    let item = biblioteca.guardar(&origem, "teste").unwrap().item();
    let leitor = biblioteca.leitor().unwrap();
    biblioteca.mandar_para_lixeira(item).unwrap();
    assert!(leitor.indice().unwrap().is_empty());
    assert!(biblioteca.original(item).unwrap().exists());
    biblioteca.trazer_da_lixeira(item).unwrap();
    assert_eq!(leitor.indice().unwrap().len(), 1);
}

#[test]
fn mandar_duas_vezes_para_a_lixeira_avisa() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    let item = biblioteca.guardar(&origem, "teste").unwrap().item();
    biblioteca.mandar_para_lixeira(item).unwrap();
    assert!(matches!(
        biblioteca.mandar_para_lixeira(item),
        Err(Erro::ItemInexistente)
    ));
}

#[test]
fn outro_app_fica_sabendo_do_que_mudou_desde_a_ultima_vez() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut primeiro = Biblioteca::abrir(dentro.path()).unwrap();
    let outro = Biblioteca::abrir(dentro.path()).unwrap().leitor().unwrap();
    let item = primeiro.guardar(&origem, "teste").unwrap().item();
    let vistas = outro.mudancas_desde(0).unwrap();
    assert_eq!(vistas.len(), 1);
    primeiro.mandar_para_lixeira(item).unwrap();
    let novas = outro.mudancas_desde(vistas[0].numero).unwrap();
    assert_eq!(
        novas.iter().map(|m| (m.item, m.acao)).collect::<Vec<_>>(),
        [(item, Acao::FoiParaLixeira)]
    );
}

#[test]
fn varios_apps_guardam_ao_mesmo_tempo_sem_perder_nada() {
    let (fora, dentro) = (pasta(), pasta());
    thread::scope(|linhas| {
        for app in 0..4_u8 {
            let (fora, dentro) = (fora.path(), dentro.path());
            linhas.spawn(move || {
                let mut biblioteca = Biblioteca::abrir(dentro).unwrap();
                for numero in 0..10_u8 {
                    let origem = imagem(fora, &format!("{app}-{numero}.png"), [app, numero, 0]);
                    biblioteca.guardar(&origem, "teste").unwrap();
                }
            });
        }
    });
    let leitor = Biblioteca::abrir(dentro.path()).unwrap().leitor().unwrap();
    assert_eq!(leitor.indice().unwrap().len(), 40);
    assert_eq!(leitor.mudancas_desde(0).unwrap().len(), 40);
}

#[test]
fn foto_de_celular_deitada_aparece_em_pe() {
    const GIRAR_90_GRAUS: [u8; 26] = [
        b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    let (fora, dentro) = (pasta(), pasta());
    let origem = fora.path().join("foto.jpg");
    let mut codificador = JpegEncoder::new(fs::File::create(&origem).unwrap());
    codificador
        .set_exif_metadata(GIRAR_90_GRAUS.to_vec())
        .unwrap();
    RgbImage::from_pixel(80, 40, Rgb([9, 9, 9]))
        .write_with_encoder(codificador)
        .unwrap();
    let mut biblioteca = Biblioteca::abrir(dentro.path()).unwrap();
    biblioteca.guardar(&origem, "teste").unwrap();
    let indice = biblioteca.leitor().unwrap().indice().unwrap();
    assert_eq!((indice[0].largura, indice[0].altura), (40, 80));
}
