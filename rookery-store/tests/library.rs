mod common;

use std::fs;

use common::{abrir, arquivos, guardar_texto, imagem, pasta, texto};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use rookery_store::{
    Acao, Autor, Biblioteca, Consulta, Erro, Guardado, LADO_DA_MINIATURA, Leitor, Situacao, Tipo,
};

#[test]
fn original_fica_identico_ao_que_entrou() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "gato.PNG", [200, 40, 10]);
    let mut biblioteca = abrir(dentro.path());
    let guardado = biblioteca.guardar(&origem).unwrap();
    let original = biblioteca.original(guardado.item()).unwrap();
    assert_eq!(fs::read(&origem).unwrap(), fs::read(&original).unwrap());
    assert_eq!(original.extension().unwrap(), "png");
}

#[test]
fn conteudo_repetido_nao_ocupa_espaco_de_novo() {
    let (fora, dentro) = (pasta(), pasta());
    let primeira = imagem(fora.path(), "a.png", [1, 2, 3]);
    let segunda = imagem(fora.path(), "b.png", [1, 2, 3]);
    let mut biblioteca = abrir(dentro.path());
    assert!(matches!(
        biblioteca.guardar(&primeira).unwrap(),
        Guardado::Novo(_)
    ));
    assert!(matches!(
        biblioteca.guardar(&segunda).unwrap(),
        Guardado::Repetido(_)
    ));
    assert_eq!(arquivos(&dentro.path().join("originais")).len(), 1);
    assert_eq!(
        biblioteca
            .leitor()
            .unwrap()
            .procurar(&Consulta::default())
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn indice_traz_medidas_e_cor_sem_abrir_a_imagem() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [200, 40, 10]);
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&origem).unwrap();
    let indice = biblioteca
        .leitor()
        .unwrap()
        .procurar(&Consulta::default())
        .unwrap();
    assert_eq!((indice[0].largura, indice[0].altura), (800, 400));
    assert_eq!(indice[0].cor, [200, 40, 10]);
}

#[test]
fn miniatura_cabe_no_lado_maximo_e_guarda_a_proporcao() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [9, 9, 9]);
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&origem).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.procurar(&Consulta::default()).unwrap()[0].ordem;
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
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&origem).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.procurar(&Consulta::default()).unwrap()[0].ordem;
    let miniatura = image::load_from_memory(&leitor.miniatura(ordem).unwrap().unwrap()).unwrap();
    assert_eq!(miniatura.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn arquivo_danificado_entra_sem_miniatura() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = fora.path().join("quebrada.jpg");
    fs::write(&origem, b"isto nao e uma imagem").unwrap();
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&origem).unwrap();
    let leitor = biblioteca.leitor().unwrap();
    let ordem = leitor.procurar(&Consulta::default()).unwrap()[0].ordem;
    assert_eq!(leitor.miniatura(ordem).unwrap(), None);
}

#[test]
fn arquivo_que_nao_existe_nao_deixa_rastro() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let erro = biblioteca
        .guardar(&fora.path().join("sumiu.png"))
        .unwrap_err();
    assert!(matches!(erro, Erro::Arquivo { .. }));
    assert!(arquivos(&dentro.path().join("originais")).is_empty());
    assert!(
        biblioteca
            .leitor()
            .unwrap()
            .procurar(&Consulta::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn item_volta_da_lixeira_com_o_original() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca.guardar(&origem).unwrap().item();
    let leitor = biblioteca.leitor().unwrap();
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    assert!(leitor.procurar(&Consulta::default()).unwrap().is_empty());
    assert!(biblioteca.original(item).unwrap().exists());
    biblioteca.trazer_da_lixeira(&[item]).unwrap();
    assert_eq!(leitor.procurar(&Consulta::default()).unwrap().len(), 1);
}

#[test]
fn mandar_duas_vezes_para_a_lixeira_avisa() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut biblioteca = abrir(dentro.path());
    let item = biblioteca.guardar(&origem).unwrap().item();
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    assert!(matches!(
        biblioteca.mandar_para_lixeira(&[item]),
        Err(Erro::ItemInexistente)
    ));
}

#[test]
fn outro_app_fica_sabendo_do_que_mudou_desde_a_ultima_vez() {
    let (fora, dentro) = (pasta(), pasta());
    let origem = imagem(fora.path(), "a.png", [5, 5, 5]);
    let mut primeiro = abrir(dentro.path());
    let outro = abrir(dentro.path()).leitor().unwrap();
    let item = primeiro.guardar(&origem).unwrap().item();
    let vistas = outro.mudancas_desde(0).unwrap();
    assert_eq!(vistas.len(), 1);
    primeiro.mandar_para_lixeira(&[item]).unwrap();
    let novas = outro.mudancas_desde(vistas[0].numero).unwrap();
    assert_eq!(
        novas.iter().map(|m| (m.item, m.acao)).collect::<Vec<_>>(),
        [(Some(item), Acao::FoiParaLixeira)]
    );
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
    let mut biblioteca = abrir(dentro.path());
    biblioteca.guardar(&origem).unwrap();
    let indice = biblioteca
        .leitor()
        .unwrap()
        .procurar(&Consulta::default())
        .unwrap();
    assert_eq!((indice[0].largura, indice[0].altura), (40, 80));
}

#[test]
fn abrir_uma_pasta_que_sumiu_nao_cria_outra_biblioteca() {
    let fora = pasta();
    let sumida = fora.path().join("disco/biblioteca");
    for resposta in [
        Biblioteca::abrir(&sumida, Autor::tela("teste")).map(drop),
        Leitor::abrir(&sumida).map(drop),
    ] {
        assert!(matches!(
            resposta,
            Err(Erro::BibliotecaNaoEncontrada { .. })
        ));
    }
    assert!(!sumida.exists());
}

#[test]
fn biblioteca_nao_nasce_no_meio_de_outros_arquivos() {
    let ocupada = pasta();
    texto(ocupada.path(), "tese.txt", "importante");
    let resposta = Biblioteca::abrir_ou_criar(ocupada.path(), Autor::tela("teste"));
    assert!(matches!(resposta, Err(Erro::PastaOcupada { .. })));
    assert_eq!(arquivos(ocupada.path()).len(), 1);
}

#[test]
fn cada_formato_entra_com_o_tipo_e_a_situacao_certos() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let casos = [
        (
            imagem(fora.path(), "a.png", [1, 1, 1]),
            Tipo::Imagem,
            Situacao::Inteiro,
        ),
        (
            texto(fora.path(), "b.jpg", "quebrada"),
            Tipo::Imagem,
            Situacao::Danificado,
        ),
        (
            texto(fora.path(), "c.heic", "sem leitor"),
            Tipo::Imagem,
            Situacao::SemPrevia,
        ),
        (
            texto(fora.path(), "d.mp4", "filme"),
            Tipo::Video,
            Situacao::SemPrevia,
        ),
        (
            texto(fora.path(), "e.glb", "modelo"),
            Tipo::Modelo3d,
            Situacao::SemPrevia,
        ),
        (
            texto(fora.path(), "f", "sem nome"),
            Tipo::Outro,
            Situacao::SemPrevia,
        ),
    ];
    for (origem, tipo, situacao) in casos {
        let item = biblioteca.guardar(&origem).unwrap().item();
        let ficha = biblioteca.leitor().unwrap().ficha(item).unwrap();
        assert_eq!((ficha.tipo, ficha.situacao), (tipo, situacao), "{origem:?}");
        assert!(ficha.original.is_file());
    }
}

#[test]
fn mesmo_conteudo_com_outra_extensao_ocupa_um_arquivo_so() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let jpg = texto(fora.path(), "a.jpg", "igual");
    let jpeg = texto(fora.path(), "b.jpeg", "igual");
    biblioteca.guardar(&jpg).unwrap();
    let item = biblioteca.guardar(&jpeg).unwrap().item();
    assert_eq!(arquivos(&dentro.path().join("originais")).len(), 1);
    assert!(biblioteca.original(item).unwrap().is_file());
}

#[test]
fn original_apagado_entre_preparar_e_registrar_e_recusado() {
    let (fora, dentro) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let origem = texto(fora.path(), "a.txt", "some");
    let preparado = Biblioteca::preparar(dentro.path(), &origem).unwrap();
    for original in arquivos(&dentro.path().join("originais")) {
        fs::remove_file(original).unwrap();
    }
    assert!(matches!(
        biblioteca.registrar([&preparado]),
        Err(Erro::OriginalSumiu)
    ));
    assert_eq!(biblioteca.leitor().unwrap().quantos().unwrap(), 0);
}

#[test]
fn miniaturas_estragadas_nao_impedem_de_abrir() {
    let dentro = pasta();
    guardar_texto(&mut abrir(dentro.path()), "a.txt", "um");
    fs::write(dentro.path().join("miniaturas.db"), [7; 9000]).unwrap();
    assert_eq!(abrir(dentro.path()).leitor().unwrap().quantos().unwrap(), 1);
}
