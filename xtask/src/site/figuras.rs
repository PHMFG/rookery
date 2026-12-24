use super::IMAGENS;
use crate::{Resultado, raiz};

const TEMAS: [&str; 2] = ["claro", "escuro"];
const PIXELS_POR_PONTO: usize = 2;
const FORMATOS: [&str; 2] = ["png", "jpg"];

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
        imagens: &[
            (
                "escrita",
                "Campo, campo com sugestões, área de texto, número, busca e seletor",
            ),
            (
                "sugestoes",
                "Lista de sugestões aberta, com a segunda opção em destaque",
            ),
        ],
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
            let imagem = com_formato(&format!("{nome}-{tema}"))?;
            let (largura, altura) = medida(&imagem)?;
            Ok(format!(
                "<img class=\"no-{tema}\" src=\"imagens/{imagem}\" width=\"{largura}\" \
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
            let imagem = com_formato(&caminho)?;
            let (largura, altura) = medida(&imagem)?;
            existe(&format!("{caminho}.gif"))?;
            Ok(format!(
                "<img class=\"no-{tema}\" src=\"imagens/{imagem}\" \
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

fn com_formato(nome: &str) -> Resultado<String> {
    FORMATOS
        .iter()
        .map(|formato| format!("{nome}.{formato}"))
        .find(|arquivo| existe(arquivo).is_ok())
        .ok_or_else(|| format!("{IMAGENS}/{nome}: a imagem não existe").into())
}

fn existe(nome: &str) -> Resultado<()> {
    if raiz().join(IMAGENS).join(nome).is_file() {
        Ok(())
    } else {
        Err(format!("{IMAGENS}/{nome}: a imagem não existe").into())
    }
}

fn medida(nome: &str) -> Resultado<(usize, usize)> {
    let medida = imagesize::size(raiz().join(IMAGENS).join(nome))?;
    Ok((
        medida.width / PIXELS_POR_PONTO,
        medida.height / PIXELS_POR_PONTO,
    ))
}
