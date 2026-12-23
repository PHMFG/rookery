O único pacote que chama o macOS por conta própria com `unsafe`. Tudo o que precisa dele fica aqui, para ser fácil de revisar. Os outros pacotes proíbem `unsafe`.

```no_run
use std::time::Duration;

use rookery_macos::{desenhar, pintar, texto_do_pdf};

let pintura = pintar("foto.heic".as_ref(), 1024, Duration::from_secs(20))?;
println!("{} × {}", pintura.largura, pintura.altura);
desenhar(
    "filme.mov".as_ref(),
    "/tmp/previa.png".as_ref(),
    1024,
    Duration::from_secs(20),
)?;
let comeco = texto_do_pdf("receita.pdf".as_ref(), 12_000);
# Ok::<(), rookery_macos::Falha>(())
```

`pintar` pede ao serviço de prévias do macOS, o mesmo do Finder, a imagem do arquivo. A `Pintura` traz os pontos em sRGB, linha por linha, com vermelho, verde, azul e opacidade em um byte cada. Quem abre o arquivo é um processo do sistema, então um arquivo estragado não leva o app junto. Se passar do prazo, o pedido é cancelado e a resposta é `Falha::Demorou`.

`desenhar` faz o mesmo pedido e grava um PNG. Prefira `pintar` quando a cor importa: se a imagem tem uma cor fora do sRGB, o macOS escurece o PNG inteiro em uns 4% para acomodá-la.

`texto_do_pdf` devolve as primeiras letras do que está escrito, ou `None` em um PDF que só tem imagem.

Um app quase nunca usa este pacote direto. Para abrir qualquer arquivo como imagem, use o `rookery-preview`.
