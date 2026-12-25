use super::IMAGES;
use crate::{TaskResult, root};

const THEMES: [&str; 2] = ["claro", "escuro"];
const PIXELS_PER_POINT: usize = 2;
const FORMATS: [&str; 2] = ["png", "jpg"];

pub struct Figure {
    pub guide: &'static str,
    pub section: &'static str,
    pub images: &'static [(&'static str, &'static str)],
}

pub const TOP: &str = "";

pub const FIGURES: [Figure; 10] = [
    Figure {
        guide: "example",
        section: TOP,
        images: &[("exemplo", "Barra lateral, busca e mosaico de fotos")],
    },
    Figure {
        guide: "gallery",
        section: TOP,
        images: &[("larga", "Barra lateral, painel com mosaico e inspetor")],
    },
    Figure {
        guide: "ui",
        section: "Botões e escolhas",
        images: &[(
            "escolhas",
            "Botões, segmentado, deslizante, medidor, interruptor e marca de seleção",
        )],
    },
    Figure {
        guide: "ui",
        section: "Texto",
        images: &[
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
    Figure {
        guide: "ui",
        section: "O que flutua",
        images: &[
            ("dialogo", "Diálogo que pede o nome de uma pasta"),
            ("menu", "Menu aberto embaixo do botão"),
            ("aviso", "Aviso com o andamento e o botão Parar"),
        ],
    },
    Figure {
        guide: "ui",
        section: "Moldura da janela",
        images: &[
            ("media", "Janela média, com barra lateral e painel"),
            ("navegacao", "Itens da barra lateral, abas e trilha"),
        ],
    },
    Figure {
        guide: "ui",
        section: "Mosaico",
        images: &[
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
    Figure {
        guide: "ui",
        section: "Imagem com zoom",
        images: &[
            ("visor", "A imagem inteira, com duas anotações presas a ela"),
            (
                "visor-de-perto",
                "A mesma imagem no tamanho real, com as anotações no mesmo ponto",
            ),
        ],
    },
    Figure {
        guide: "ui",
        section: "Rolagem e espera",
        images: &[(
            "espera",
            "Progresso, cartões em espera, barra de rolagem e área de soltar",
        )],
    },
    Figure {
        guide: "ui",
        section: "Arquivos que chegam",
        images: &[(
            "itens",
            "Textos, etiquetas, propriedades, paleta e cartões de item",
        )],
    },
];

pub fn photo(name: &str, description: &str) -> TaskResult<String> {
    let images: TaskResult<Vec<String>> = THEMES
        .iter()
        .map(|theme| {
            let image = with_extension(&format!("{name}-{theme}"))?;
            let (width, height) = dimensions(&image)?;
            Ok(format!(
                "<img class=\"no-{theme}\" src=\"imagens/{image}\" width=\"{width}\" \
                 height=\"{height}\" loading=\"lazy\" alt=\"{description}\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"foto\">{}</figure>",
        images?.concat()
    ))
}

pub fn motion(file: &str, name: &str, phrase: &str) -> TaskResult<String> {
    let images: TaskResult<Vec<String>> = THEMES
        .iter()
        .map(|theme| {
            let path = format!("movimentos/{file}-{theme}");
            let image = with_extension(&path)?;
            let (width, height) = dimensions(&image)?;
            exists(&format!("{path}.gif"))?;
            Ok(format!(
                "<img class=\"no-{theme}\" src=\"imagens/{image}\" \
                 data-filme=\"imagens/{path}.gif\" width=\"{width}\" height=\"{height}\" \
                 loading=\"lazy\" alt=\"\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"movimento\"><div class=\"palco\">{}</div><figcaption>\
         <span><strong>{name}</strong>{phrase}</span>\
         <button class=\"botao varre\" type=\"button\" aria-label=\"Repetir {name}\">Repetir</button>\
         </figcaption></figure>",
        images?.concat()
    ))
}

fn with_extension(name: &str) -> TaskResult<String> {
    FORMATS
        .iter()
        .map(|format| format!("{name}.{format}"))
        .find(|file| exists(file).is_ok())
        .ok_or_else(|| format!("{IMAGES}/{name}: a imagem não existe").into())
}

fn exists(name: &str) -> TaskResult<()> {
    if root().join(IMAGES).join(name).is_file() {
        Ok(())
    } else {
        Err(format!("{IMAGES}/{name}: a imagem não existe").into())
    }
}

fn dimensions(name: &str) -> TaskResult<(usize, usize)> {
    let dimensions = imagesize::size(root().join(IMAGES).join(name))?;
    Ok((
        dimensions.width / PIXELS_PER_POINT,
        dimensions.height / PIXELS_PER_POINT,
    ))
}
