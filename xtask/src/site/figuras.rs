use std::fs::File;
use std::io::Read;

use super::IMAGENS;
use crate::{Resultado, raiz};

const TEMAS: [&str; 2] = ["claro", "escuro"];
const PIXELS_POR_PONTO: u32 = 2;
const COMECO_DO_PNG: usize = 24;

pub struct Figura {
    pub guia: &'static str,
    pub secao: &'static str,
    pub imagens: &'static [(&'static str, &'static str)],
}

pub const TOPO: &str = "";

pub const FIGURAS: [Figura; 10] = [
    Figura {
        guia: "exemplo",
        secao: TOPO,
        imagens: &[("exemplo", "Barra lateral, busca e mosaico de fotos")],
    },
    Figura {
        guia: "galeria",
        secao: TOPO,
        imagens: &[("larga", "Barra lateral, painel com mosaico e inspetor")],
    },
    Figura {
        guia: "ui",
        secao: "Botões e escolhas",
        imagens: &[(
            "escolhas",
            "Botões, segmentado, deslizante, medidor, interruptor e marca de seleção",
        )],
    },
    Figura {
        guia: "ui",
        secao: "Texto",
        imagens: &[(
            "escrita",
            "Campo, campo com erro, área de texto, número, busca e seletor",
        )],
    },
    Figura {
        guia: "ui",
        secao: "O que flutua",
        imagens: &[
            ("dialogo", "Diálogo que pede o nome de uma pasta"),
            ("menu", "Menu aberto embaixo do botão"),
            ("aviso", "Aviso com o andamento e o botão Parar"),
        ],
    },
    Figura {
        guia: "ui",
        secao: "Moldura da janela",
        imagens: &[
            ("media", "Janela média, com barra lateral e painel"),
            ("navegacao", "Itens da barra lateral, abas e trilha"),
        ],
    },
    Figura {
        guia: "ui",
        secao: "Mosaico",
        imagens: &[
            ("mosaico", "Mosaico com legendas e dois itens escolhidos"),
            (
                "selos",
                "Selos sobre as fotos e, no item sob o mouse, as ações",
            ),
            ("grade", "Os mesmos itens em grade, com quadros iguais"),
            ("lista", "Os mesmos itens em lista"),
            ("colunas", "A lista com as colunas que o app escolheu"),
        ],
    },
    Figura {
        guia: "ui",
        secao: "Imagem com zoom",
        imagens: &[
            ("visor", "A imagem inteira, com duas anotações presas a ela"),
            (
                "visor-de-perto",
                "A mesma imagem no tamanho real, com as anotações no mesmo ponto",
            ),
        ],
    },
    Figura {
        guia: "ui",
        secao: "Rolagem e espera",
        imagens: &[(
            "espera",
            "Progresso, cartões em espera, barra de rolagem e área de soltar",
        )],
    },
    Figura {
        guia: "ui",
        secao: "Arquivos que chegam",
        imagens: &[(
            "itens",
            "Textos, etiquetas, propriedades, paleta e cartões de item",
        )],
    },
];

pub fn foto(nome: &str, descricao: &str) -> Resultado<String> {
    let imagens: Resultado<Vec<String>> = TEMAS
        .iter()
        .map(|tema| {
            let (largura, altura) = medida(&format!("{nome}-{tema}.png"))?;
            Ok(format!(
                "<img class=\"no-{tema}\" src=\"imagens/{nome}-{tema}.png\" width=\"{largura}\" \
                 height=\"{altura}\" loading=\"lazy\" alt=\"{descricao}\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"foto\">{}</figure>",
        imagens?.concat()
    ))
}

pub fn movimento(arquivo: &str, nome: &str, frase: &str) -> Resultado<String> {
    let imagens: Resultado<Vec<String>> = TEMAS
        .iter()
        .map(|tema| {
            let caminho = format!("movimentos/{arquivo}-{tema}");
            let (largura, altura) = medida(&format!("{caminho}.png"))?;
            existe(&format!("{caminho}.gif"))?;
            Ok(format!(
                "<img class=\"no-{tema}\" src=\"imagens/{caminho}.png\" \
                 data-filme=\"imagens/{caminho}.gif\" width=\"{largura}\" height=\"{altura}\" \
                 loading=\"lazy\" alt=\"\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"movimento\"><div class=\"palco\">{}</div><figcaption>\
         <span><strong>{nome}</strong>{frase}</span>\
         <button class=\"botao varre\" type=\"button\" aria-label=\"Repetir {nome}\">Repetir</button>\
         </figcaption></figure>",
        imagens?.concat()
    ))
}

fn existe(nome: &str) -> Resultado<()> {
    if raiz().join(IMAGENS).join(nome).is_file() {
        Ok(())
    } else {
        Err(format!("{IMAGENS}/{nome}: a imagem não existe").into())
    }
}

fn medida(nome: &str) -> Resultado<(u32, u32)> {
    existe(nome)?;
    let mut comeco = [0; COMECO_DO_PNG];
    File::open(raiz().join(IMAGENS).join(nome))?.read_exact(&mut comeco)?;
    let [.., l1, l2, l3, l4, a1, a2, a3, a4] = comeco;
    let em_pontos = |pixels| u32::from_be_bytes(pixels) / PIXELS_POR_PONTO;
    Ok((em_pontos([l1, l2, l3, l4]), em_pontos([a1, a2, a3, a4])))
}
