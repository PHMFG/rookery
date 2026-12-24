use std::fs;
use std::path::{Path, PathBuf};

use gpui::{AnyView, App, AppContext, Window};
use rookery_ui::{TileSource, ViewMode};

use crate::components::{Assunto, Exemplo, Pecas};
use crate::files::{em_imagem, sem_sobra_embaixo};
use crate::motions::photos::Aves;
use crate::{
    ESCREVER_SA, NO_TUIUIU, album, com_aves, com_aviso, com_colunas, com_dialogo, com_menu,
    com_selos, com_sugestoes, fotografar, fotografar_depois, image_viewer, strips,
};

const PASTA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/public/images");
const COLUNA_DO_TEXTO: f32 = 672.0;
const SOBRA: f32 = 1600.0;
const MARGEM_EMBAIXO: u32 = 24;
const FOTOS: usize = 18;

const ASSUNTOS: [(&str, &[Assunto]); 5] = [
    ("escolhas", &[Assunto::Escolhas]),
    ("escrita", &[Assunto::Escrita]),
    ("navegacao", &[Assunto::Navegacao]),
    ("itens", &[Assunto::Itens]),
    ("espera", &[Assunto::Espera]),
];

pub(crate) fn ilustrar() {
    let pasta = Path::new(PASTA);
    fs::create_dir_all(pasta).expect("a pasta das imagens aceita escrita");
    if std::env::var("TIRA").is_err() {
        ilustrar_pecas(pasta);
        ilustrar_o_exemplo(pasta);
    }
    strips::animar(&pasta.join("movimentos"));
    println!("imagens em {}", pasta.display());
}

fn ilustrar_pecas(pasta: &Path) {
    for (nome, assuntos) in ASSUNTOS {
        for (imagem, sufixo) in fotografar((COLUNA_DO_TEXTO, SOBRA), move |janela, cx| {
            cx.new(|cx| Pecas::novas(assuntos, janela, cx)).into()
        }) {
            em_imagem(
                &sem_sobra_embaixo(&imagem, MARGEM_EMBAIXO),
                pasta,
                &format!("{nome}-{sufixo}"),
            );
        }
    }
    ilustrar_uma(pasta, "menu", (COLUNA_DO_TEXTO, 232.0), com_menu);
    ilustrar_uma(pasta, "dialogo", (COLUNA_DO_TEXTO, 320.0), com_dialogo);
    ilustrar_uma(pasta, "aviso", (COLUNA_DO_TEXTO, 120.0), com_aviso);
    ilustrar_uma(pasta, "mosaico", (COLUNA_DO_TEXTO, 480.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::Mosaic)
    });
    for (imagem, sufixo) in fotografar_depois((COLUNA_DO_TEXTO, 320.0), &ESCREVER_SA, com_sugestoes)
    {
        em_imagem(&imagem, pasta, &format!("sugestoes-{sufixo}"));
    }
    for (imagem, sufixo) in fotografar_depois((COLUNA_DO_TEXTO, 480.0), &NO_TUIUIU, com_selos) {
        em_imagem(&imagem, pasta, &format!("selos-{sufixo}"));
    }
    ilustrar_uma(pasta, "grade", (COLUNA_DO_TEXTO, 480.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::Grid)
    });
    ilustrar_uma(pasta, "lista", (COLUNA_DO_TEXTO, 320.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::List)
    });
    ilustrar_uma(pasta, "colunas", (COLUNA_DO_TEXTO, 320.0), com_colunas);
    for (nome, zoom) in image_viewer::ZOOMS {
        for (imagem, sufixo) in image_viewer::fotografar(zoom) {
            em_imagem(&imagem, pasta, &format!("{nome}-{sufixo}"));
        }
    }
    for (nome, largura) in [("larga", 1180.0), ("media", 840.0), ("compacta", 400.0)] {
        ilustrar_uma(pasta, nome, (largura, 420.0), |_, cx| {
            cx.new(Exemplo::novo).into()
        });
    }
}

fn ilustrar_uma(
    pasta: &Path,
    nome: &str,
    tamanho: (f32, f32),
    montar: fn(&mut Window, &mut App) -> AnyView,
) {
    for (imagem, sufixo) in fotografar(tamanho, montar) {
        em_imagem(&imagem, pasta, &format!("{nome}-{sufixo}"));
    }
}

fn ilustrar_o_exemplo(pasta: &Path) {
    let provisoria = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let fotos = provisoria.path().join("fotos");
    guardar_aves(&fotos);
    let caminhos: &'static (PathBuf, PathBuf) =
        Box::leak(Box::new((provisoria.path().join("biblioteca"), fotos)));
    for (imagem, sufixo) in fotografar((1040.0, 640.0), move |janela, cx| {
        album::raiz(caminhos.0.clone(), caminhos.1.clone(), janela, cx).into()
    }) {
        em_imagem(&imagem, pasta, &format!("exemplo-{sufixo}"));
    }
}

fn guardar_aves(fotos: &Path) {
    fs::create_dir(fotos).expect("a pasta temporária aceita escrita");
    let aves = Aves::novas(0..FOTOS);
    for indice in 0..FOTOS {
        let foto = aves.thumbnail(indice).expect("a foto vem com a galeria");
        fs::write(fotos.join(aves.name(indice)), foto).expect("a pasta temporária aceita escrita");
    }
}
