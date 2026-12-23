mod comum;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use comum::{abrir, guardar_texto, pasta, texto};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage};
use rookery_store::{
    Avaliacao, Biblioteca, Efeito, Erro, Ficha, Gesto, Guardado, ItemId, Leitor, Progresso, Quais,
    Repeticao,
};
use rusqlite::Connection;

const NADA: Progresso<'static> = &|_, _| {};
const DISPLAY_P3_DO_MACOS: &str = "/System/Library/ColorSync/Profiles/Display P3.icc";

struct Camera {
    largura: u32,
    altura: u32,
    para_o_lado: f32,
    filme: [f32; 3],
}

const GRANDE: Camera = Camera {
    largura: 800,
    altura: 600,
    para_o_lado: 0.0,
    filme: [1.0, 0.8, 0.5],
};

impl Camera {
    fn enquadrar(&self) -> RgbImage {
        RgbImage::from_fn(self.largura, self.altura, |x, y| {
            let x = (x as f32 + 0.5) / self.largura as f32 + self.para_o_lado;
            let y = (y as f32 + 0.5) / self.altura as f32;
            let ondas = (x * 11.0).sin() + (y * 7.0 + x * 5.0).cos() + (x * 31.0 + y * 23.0).sin();
            Rgb(self.filme.map(|peso| (110.0 + 45.0 * ondas * peso) as u8))
        })
    }

    fn fotografar(&self, caminho: &Path) -> PathBuf {
        let mut dados = Vec::new();
        self.enquadrar()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut dados, 70))
            .expect("a foto de teste é escrita");
        std::fs::write(caminho, dados).expect("a pasta temporária aceita escrita");
        caminho.to_path_buf()
    }

    fn fotografar_em_display_p3(&self, caminho: &Path) -> PathBuf {
        let perfil = std::fs::read(DISPLAY_P3_DO_MACOS).expect("o macOS traz o perfil");
        let mut dados = Vec::new();
        let mut gravador = JpegEncoder::new_with_quality(&mut dados, 90);
        gravador
            .set_icc_profile(perfil)
            .expect("o JPEG aceita perfil");
        self.enquadrar()
            .write_with_encoder(gravador)
            .expect("a foto de teste é escrita");
        std::fs::write(caminho, dados).expect("a pasta temporária aceita escrita");
        caminho.to_path_buf()
    }

    fn guardar(&self, biblioteca: &mut Biblioteca, nome: &str) -> ItemId {
        let fora = pasta();
        let foto = self.fotografar(&fora.path().join(nome));
        biblioteca.guardar(&foto).expect("a foto entra").item()
    }
}

fn em_heic(foto: &Path) -> PathBuf {
    let destino = foto.with_extension("heic");
    let saida = Command::new("/usr/bin/sips")
        .args(["-s", "format", "heic"])
        .arg(foto)
        .arg("--out")
        .arg(&destino)
        .output()
        .expect("o macOS traz o sips");
    assert!(saida.status.success(), "{saida:?}");
    destino
}

fn grupos(leitor: &Leitor) -> Vec<(Repeticao, Vec<ItemId>)> {
    let grupos = leitor.repetidos().expect("a biblioteca abre");
    grupos
        .into_iter()
        .map(|grupo| {
            let itens = grupo.itens.iter().map(|entrada| {
                leitor
                    .identificador(entrada.ordem)
                    .expect("o item do grupo existe")
            });
            (grupo.repeticao, itens.collect())
        })
        .collect()
}

fn ficha(biblioteca: &Biblioteca, item: ItemId) -> Ficha {
    biblioteca
        .leitor()
        .and_then(|leitor| leitor.ficha(item))
        .expect("o item existe")
}

#[test]
fn a_mesma_foto_em_dois_tamanhos_fica_no_mesmo_grupo() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let pequena = Camera {
        largura: 320,
        altura: 240,
        ..GRANDE
    };
    let pequena = pequena.guardar(&mut biblioteca, "pequena.jpg");
    let grande = GRANDE.guardar(&mut biblioteca, "grande.jpg");
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(
        grupos(&leitor),
        [(Repeticao::Parecidos, vec![grande, pequena])]
    );
}

#[test]
fn a_foto_do_iphone_em_heic_e_em_jpeg_fica_no_mesmo_grupo() {
    let (dentro, fora) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let colorida = Camera {
        filme: [1.0, 0.1, -0.9],
        ..GRANDE
    };
    let heic = em_heic(&colorida.fotografar_em_display_p3(&fora.path().join("original.jpg")));
    let menor = Camera {
        largura: 400,
        altura: 300,
        ..colorida
    }
    .fotografar_em_display_p3(&fora.path().join("enviada.jpg"));
    let itens = [heic, menor].map(|foto| biblioteca.guardar(&foto).expect("a foto entra").item());
    assert_eq!(
        grupos(&biblioteca.leitor().unwrap()),
        [(Repeticao::Parecidos, itens.to_vec())]
    );
}

#[test]
fn outra_foto_da_mesma_cena_nao_e_a_mesma_foto() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let outras = [
        GRANDE,
        Camera {
            para_o_lado: 0.02,
            ..GRANDE
        },
        Camera {
            filme: [0.5, 0.8, 1.0],
            ..GRANDE
        },
        Camera {
            largura: 600,
            altura: 600,
            ..GRANDE
        },
    ];
    for (numero, camera) in outras.iter().enumerate() {
        camera.guardar(&mut biblioteca, &format!("{numero}.jpg"));
    }
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(grupos(&leitor), []);
    assert_eq!(leitor.quantos().unwrap(), 4);
}

#[test]
fn o_mesmo_arquivo_duas_vezes_sao_dois_itens_e_um_original() {
    let (dentro, fora) = (pasta(), pasta());
    let mut biblioteca = abrir(dentro.path());
    let nota = texto(fora.path(), "nota.txt", "igual");
    let Guardado::Novo(primeiro) = biblioteca.guardar(&nota).unwrap() else {
        unreachable!("a biblioteca estava vazia")
    };
    let Guardado::Repetido(segundo) = biblioteca.guardar(&nota).unwrap() else {
        unreachable!("o arquivo já estava na biblioteca")
    };
    guardar_texto(&mut biblioteca, "outra.txt", "diferente");
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(
        grupos(&leitor),
        [(Repeticao::Iguais, vec![primeiro, segundo])]
    );
    assert_eq!(leitor.resumo().unwrap().originais, 2);
}

#[test]
fn o_que_esta_na_lixeira_nao_conta_como_repetido() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let copias = [
        guardar_texto(&mut biblioteca, "a.txt", "igual"),
        guardar_texto(&mut biblioteca, "b.txt", "igual"),
        GRANDE.guardar(&mut biblioteca, "grande.jpg"),
        Camera {
            largura: 400,
            altura: 300,
            ..GRANDE
        }
        .guardar(&mut biblioteca, "media.jpg"),
    ];
    let leitor = biblioteca.leitor().unwrap();
    assert_eq!(grupos(&leitor).len(), 2);
    biblioteca
        .mandar_para_lixeira(&[copias[0], copias[3]])
        .unwrap();
    assert_eq!(grupos(&leitor), []);
}

#[test]
fn juntar_soma_a_organizacao_e_volta_com_um_desfazer() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let fica = guardar_texto(&mut biblioteca, "a.txt", "igual");
    let sai = guardar_texto(&mut biblioteca, "b.txt", "igual");
    let praia = biblioteca.criar_pasta("Praia", None).unwrap();
    let viagem = biblioteca.criar_pasta("Viagem", None).unwrap();
    biblioteca.por_na_pasta(&[fica, sai], praia).unwrap();
    biblioteca.por_na_pasta(&[sai], viagem).unwrap();
    biblioteca.etiquetar(&[fica], &["mar"]).unwrap();
    biblioteca.etiquetar(&[sai], &["mar", "sol"]).unwrap();
    biblioteca.anotar(fica, "de manhã").unwrap();
    biblioteca.anotar(sai, "com a família").unwrap();
    biblioteca.avaliar(&[sai], Avaliacao::MAIOR).unwrap();
    biblioteca
        .dizer_de_onde_veio(sai, "https://exemplo.com")
        .unwrap();
    let antes = (ficha(&biblioteca, fica), ficha(&biblioteca, sai));

    biblioteca.juntar(fica, &[fica, sai]).unwrap();
    let junto = ficha(&biblioteca, fica);
    assert_eq!(junto.nome, "a.txt");
    assert_eq!(junto.pastas, [praia, viagem]);
    assert_eq!(junto.etiquetas, ["mar", "sol"]);
    assert_eq!(junto.nota, "de manhã\n\ncom a família");
    assert_eq!(junto.avaliacao, Avaliacao::MAIOR);
    assert_eq!(junto.endereco, "https://exemplo.com");
    assert!(junto.lixeira_em.is_none());
    assert!(ficha(&biblioteca, sai).lixeira_em.is_some());
    assert_eq!(grupos(&biblioteca.leitor().unwrap()), []);

    assert_eq!(biblioteca.desfazer().unwrap(), Gesto::Juntar);
    assert_eq!((ficha(&biblioteca, fica), ficha(&biblioteca, sai)), antes);
    assert_eq!(biblioteca.refazer().unwrap(), Gesto::Juntar);
    assert_eq!(ficha(&biblioteca, fica), junto);
}

#[test]
fn juntar_de_novo_nao_repete_a_nota() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens: Vec<_> = ["a.txt", "b.txt", "c.txt"]
        .map(|nome| guardar_texto(&mut biblioteca, nome, "igual"))
        .into();
    for item in &itens[1..] {
        biblioteca.anotar(*item, "mesma nota").unwrap();
    }
    biblioteca.juntar(itens[0], &itens).unwrap();
    assert_eq!(ficha(&biblioteca, itens[0]).nota, "mesma nota");
}

#[test]
fn nada_se_junta_se_um_dos_itens_ja_esta_na_lixeira() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let itens: Vec<_> = ["a.txt", "b.txt", "c.txt"]
        .map(|nome| guardar_texto(&mut biblioteca, nome, "igual"))
        .into();
    biblioteca.etiquetar(&itens[1..2], &["mar"]).unwrap();
    biblioteca.mandar_para_lixeira(&itens[2..]).unwrap();
    for (fica, saem) in [(itens[0], &itens[1..]), (itens[2], &itens[..1])] {
        assert!(matches!(
            biblioteca.juntar(fica, saem),
            Err(Erro::ItemInexistente)
        ));
    }
    assert!(ficha(&biblioteca, itens[0]).etiquetas.is_empty());
    assert_eq!(biblioteca.leitor().unwrap().quantos().unwrap(), 2);
}

#[test]
fn sem_as_assinaturas_so_os_iguais_aparecem_ate_preparar() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    GRANDE.guardar(&mut biblioteca, "grande.jpg");
    let pequena = Camera {
        largura: 400,
        altura: 300,
        ..GRANDE
    };
    pequena.guardar(&mut biblioteca, "pequena.jpg");
    guardar_texto(&mut biblioteca, "a.txt", "igual");
    guardar_texto(&mut biblioteca, "b.txt", "igual");
    drop(biblioteca);
    Connection::open(dentro.path().join("miniaturas.db"))
        .unwrap()
        .execute_batch("DROP TABLE assinatura")
        .unwrap();
    let leitor = Leitor::abrir(dentro.path()).unwrap();
    let so_iguais = grupos(&leitor);
    assert_eq!(so_iguais.len(), 1);
    assert_eq!(so_iguais[0].0, Repeticao::Iguais);

    let mut ensaio = abrir(dentro.path()).com_efeito(Efeito::Simular);
    assert_eq!(ensaio.preparar_repetidos(NADA).unwrap(), 2);
    assert_eq!(grupos(&leitor).len(), 1);
    let mut biblioteca = abrir(dentro.path());
    assert_eq!(biblioteca.preparar_repetidos(NADA).unwrap(), 2);
    assert_eq!(biblioteca.preparar_repetidos(NADA).unwrap(), 0);
    assert_eq!(grupos(&leitor).len(), 2);
}

#[test]
fn a_assinatura_acompanha_a_miniatura() {
    let dentro = pasta();
    let mut biblioteca = abrir(dentro.path());
    let item = GRANDE.guardar(&mut biblioteca, "grande.jpg");
    let assinaturas = || -> usize {
        Connection::open(dentro.path().join("miniaturas.db"))
            .unwrap()
            .query_row("SELECT count(*) FROM assinatura", [], |linha| linha.get(0))
            .unwrap()
    };
    assert_eq!(assinaturas(), 1);
    biblioteca.refazer_miniaturas(Quais::Todas, NADA).unwrap();
    assert_eq!(assinaturas(), 1);
    biblioteca.mandar_para_lixeira(&[item]).unwrap();
    biblioteca.esvaziar_lixeira(Duration::ZERO).unwrap();
    assert_eq!(assinaturas(), 0);
}
