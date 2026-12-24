Abre como imagem quase qualquer arquivo: foto, vídeo, modelo 3D, PDF e fonte.

```no_run
use rookery_preview::{Falha, abrir};

match abrir("cadeira.glb".as_ref(), 1024) {
    Ok(desenho) => println!("{} × {}", desenho.largura, desenho.altura),
    Err(Falha::SemPrevia) => println!("este tipo não tem imagem"),
    Err(Falha::Danificado(causa)) => println!("{causa}"),
}
```

| Arquivo | Quem desenha |
| :- | :- |
| JPEG, PNG, WebP, GIF | O Rookery, no tamanho original |
| GLB, glTF | O Rookery: o modelo com a textura, visto de lado e de cima, com fundo transparente |
| HEIC, AVIF, TIFF, PSD, SVG, RAW, JPEG XL, BMP | O macOS |
| MP4, MOV, M4V | O macOS, com um quadro do vídeo |
| PDF, DOCX, XLSX, PPTX, Pages, Numbers, Keynote, RTF | O macOS, com a primeira página |
| TTF, OTF, OBJ, STL, PLY, USDZ | O macOS |

O segundo valor de `abrir` é o maior lado da imagem, para o que é desenhado na hora. `Desenho` traz a imagem e a medida de verdade da foto ou do vídeo, que pode ser maior.

`Desenho::imagem` está sempre em sRGB. Uma foto do iPhone, que vem em Display P3, é convertida ao abrir, e o mesmo vale para Adobe RGB, ROMM RGB e os perfis de cinza. Uma cor que o sRGB não alcança vira a mais próxima. Uma imagem em sRGB ou sem perfil sai com os pontos do arquivo, sem conversão. Um perfil que não dá para ler, ou que não combina com a imagem, é deixado de lado, e a imagem abre mesmo assim.

A biblioteca já usa este pacote para as miniaturas, e o indexador, para ler o que o arquivo mostra. Um app o chama para mostrar um item grande.

`Desenho::imagem` é uma `DynamicImage`, do pacote `image`. A `Previa` da interface pede uma `RenderImage`, da GPUI, com o vermelho e o azul trocados de lugar. A função `ampliar`, no guia `exemplo.md`, faz a passagem inteira.

# O que fica sem prévia

- WebM, MKV e AVI, que o macOS não abre.
- FBX e 3MF.
- GLB compactado com Draco ou meshopt, e glTF com partes em outros arquivos.
- Um arquivo que demora mais de 20 segundos.

Esses entram na biblioteca do mesmo jeito e são achados pelo nome, pela etiqueta e pela nota.

Para ver uma prévia: `cargo run --release -p rookery-preview --example desenhar -- PASTA_DE_SAIDA ARQUIVOS`.
