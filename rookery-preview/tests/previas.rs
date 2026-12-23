use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use rookery_preview::{Falha, abrir};
use serde_json::{Value, json};
use tempfile::TempDir;

const LADO: u32 = 256;

fn pasta() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

fn gravar(pasta: &Path, nome: &str, dados: &[u8]) -> PathBuf {
    let caminho = pasta.join(nome);
    fs::write(&caminho, dados).expect("o arquivo de teste é gravado");
    caminho
}

fn textura(cor: [u8; 3]) -> Vec<u8> {
    let mut dados = std::io::Cursor::new(Vec::new());
    DynamicImage::from(RgbImage::from_pixel(4, 4, Rgb(cor)))
        .write_to(&mut dados, ImageFormat::Png)
        .expect("a textura de teste é escrita");
    dados.into_inner()
}

struct Modelo {
    descricao: Value,
    binario: Vec<u8>,
}

impl Modelo {
    fn quadrado(cor: [u8; 3]) -> Self {
        let mut binario = Vec::new();
        for ponto in [
            [0.0_f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ] {
            ponto
                .iter()
                .for_each(|valor| binario.extend(valor.to_le_bytes()));
        }
        for ponto in [[0.0_f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            ponto
                .iter()
                .for_each(|valor| binario.extend(valor.to_le_bytes()));
        }
        for canto in [0_u16, 1, 2, 0, 2, 3] {
            binario.extend(canto.to_le_bytes());
        }
        let imagem = textura(cor);
        let descricao = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{
                "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
                "indices": 2,
                "material": 0
            }] }],
            "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
            "textures": [{ "source": 0 }],
            "images": [{ "bufferView": 3, "mimeType": "image/png" }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2" },
                { "bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
                { "buffer": 0, "byteOffset": 48, "byteLength": 32 },
                { "buffer": 0, "byteOffset": 80, "byteLength": 12 },
                { "buffer": 0, "byteOffset": 92, "byteLength": imagem.len() }
            ],
            "buffers": [{ "byteLength": binario.len() + imagem.len() }]
        });
        binario.extend(imagem);
        Self { descricao, binario }
    }

    fn em_glb(&self) -> Vec<u8> {
        let mut texto = self.descricao.to_string().into_bytes();
        texto.resize(texto.len().next_multiple_of(4), b' ');
        let mut binario = self.binario.clone();
        binario.resize(binario.len().next_multiple_of(4), 0);
        let tamanho = |bytes: usize| u32::try_from(bytes).expect("o modelo de teste é pequeno");
        let mut glb = b"glTF".to_vec();
        glb.extend(2_u32.to_le_bytes());
        glb.extend(tamanho(12 + 8 + texto.len() + 8 + binario.len()).to_le_bytes());
        for (nome, pedaco) in [(b"JSON", &texto), (b"BIN\0", &binario)] {
            glb.extend(tamanho(pedaco.len()).to_le_bytes());
            glb.extend(nome);
            glb.extend(pedaco);
        }
        glb
    }
}

fn cor_do_meio(imagem: &DynamicImage) -> [u8; 4] {
    let imagem = imagem.to_rgba8();
    imagem.get_pixel(imagem.width() / 2, imagem.height() / 2).0
}

#[test]
fn modelo_3d_sai_com_a_textura_e_o_fundo_transparente() {
    let pasta = pasta();
    let glb = Modelo::quadrado([220, 30, 20]).em_glb();
    let desenho = abrir(&gravar(pasta.path(), "peça.GLB", &glb), LADO).unwrap();
    assert_eq!(desenho.largura.max(desenho.altura), LADO);
    let [vermelho, verde, azul, opacidade] = cor_do_meio(&desenho.imagem);
    assert!(
        vermelho > 100 && verde < 80 && azul < 80,
        "{vermelho} {verde} {azul}"
    );
    assert_eq!(opacidade, 255);
    assert_eq!(desenho.imagem.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn modelo_com_os_dados_dentro_do_texto_tambem_abre() {
    use base64::Engine;
    let pasta = pasta();
    let mut modelo = Modelo::quadrado([20, 200, 40]);
    let dados = base64::prelude::BASE64_STANDARD.encode(&modelo.binario);
    modelo.descricao["buffers"][0]["uri"] =
        json!(format!("data:application/octet-stream;base64,{dados}"));
    let caminho = gravar(
        pasta.path(),
        "peça.gltf",
        modelo.descricao.to_string().as_bytes(),
    );
    let [vermelho, verde, ..] = cor_do_meio(&abrir(&caminho, LADO).unwrap().imagem);
    assert!(verde > 90 && vermelho < 80);
}

#[test]
fn modelo_estragado_fica_sem_previa_e_nao_derruba() {
    let pasta = pasta();
    let inteiro = Modelo::quadrado([1, 2, 3]).em_glb();
    for fim in (0..inteiro.len()).step_by(97) {
        let caminho = gravar(pasta.path(), "cortado.glb", &inteiro[..fim]);
        assert_eq!(abrir(&caminho, LADO).err(), Some(Falha::SemPrevia), "{fim}");
    }
    let estragos: [(&str, Value); 9] = [
        ("/accessors/2/count", json!(9_000_000_000_u64)),
        ("/accessors/0/count", json!(2)),
        ("/accessors/0/byteOffset", json!(u64::MAX)),
        ("/bufferViews/0/byteOffset", json!(u64::MAX)),
        ("/bufferViews/0/byteStride", json!(u64::MAX)),
        ("/bufferViews/2/byteLength", json!(3)),
        ("/nodes/0", json!({ "mesh": 0, "children": [0] })),
        ("/nodes/0", json!({ "mesh": 0, "scale": [0, 0, 0] })),
        ("/scenes/0/nodes", json!([7])),
    ];
    for (onde, valor) in estragos {
        let mut modelo = Modelo::quadrado([1, 2, 3]);
        match modelo.descricao.pointer_mut(onde) {
            Some(lugar) => *lugar = valor,
            None => {
                let (dono, nome) = onde.rsplit_once('/').unwrap();
                modelo.descricao.pointer_mut(dono).unwrap()[nome] = valor;
            }
        }
        let caminho = gravar(pasta.path(), "estragado.glb", &modelo.em_glb());
        assert_eq!(
            abrir(&caminho, LADO).err(),
            Some(Falha::SemPrevia),
            "{onde}"
        );
    }
}

#[test]
fn foto_do_iphone_abre_com_a_medida_de_verdade() {
    let pasta = pasta();
    let png = pasta.path().join("foto.png");
    RgbImage::from_pixel(1200, 400, Rgb([30, 180, 60]))
        .save(&png)
        .unwrap();
    for tipo in ["heic", "tiff", "bmp"] {
        let foto = pasta.path().join(format!("foto.{tipo}"));
        let saida = Command::new("/usr/bin/sips")
            .args(["-s", "format", tipo])
            .arg(&png)
            .arg("--out")
            .arg(&foto)
            .output()
            .unwrap();
        assert!(saida.status.success(), "{saida:?}");
        let desenho = abrir(&foto, LADO).unwrap();
        assert_eq!((desenho.largura, desenho.altura), (1200, 400), "{tipo}");
        assert_eq!(desenho.imagem.width(), LADO, "{tipo}");
        let [vermelho, verde, azul, _] = cor_do_meio(&desenho.imagem);
        assert!(verde > 140 && vermelho < 90 && azul < 110, "{tipo}");
    }
}

#[test]
fn video_mostra_um_quadro_com_a_medida_dele() {
    let video = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/amostras/azul.mp4");
    let desenho = abrir(&video, LADO).unwrap();
    assert_eq!((desenho.largura, desenho.altura), (96, 160));
    let [vermelho, _, azul, _] = cor_do_meio(&desenho.imagem);
    assert!(azul > 150 && vermelho < 90);
}

#[test]
fn imagem_comum_estragada_e_danificada_e_arquivo_sem_imagem_fica_sem_previa() {
    let pasta = pasta();
    let quebrada = gravar(pasta.path(), "quebrada.png", b"\x89PNG\r\n\x1a\n nada");
    assert!(matches!(abrir(&quebrada, LADO), Err(Falha::Danificado(_))));
    for nome in [
        "notas.txt",
        "som.mp3",
        "sem extensão",
        "filme.webm",
        "falso.heic",
        "falso.pdf",
    ] {
        let caminho = gravar(pasta.path(), nome, b"nada que se veja");
        assert_eq!(
            abrir(&caminho, LADO).err(),
            Some(Falha::SemPrevia),
            "{nome}"
        );
    }
    let sem_nome = gravar(pasta.path(), "download", &textura([1, 2, 3]));
    assert!(abrir(&sem_nome, LADO).is_ok());
}
