O único pacote que chama o macOS por conta própria com `unsafe`. Tudo o que precisa dele fica aqui, para ser fácil de revisar. Os outros pacotes proíbem `unsafe`.

```no_run
use std::time::Duration;

use rookery_macos::{desenhar, texto_do_pdf};

desenhar(
    "filme.mov".as_ref(),
    "/tmp/previa.png".as_ref(),
    1024,
    Duration::from_secs(20),
)?;
let comeco = texto_do_pdf("receita.pdf".as_ref(), 12_000);
# Ok::<(), rookery_macos::Falha>(())
```

`desenhar` pede ao serviço de prévias do macOS, o mesmo do Finder, uma imagem PNG do arquivo. Quem abre o arquivo é um processo do sistema, então um arquivo estragado não leva o app junto. Se passar do prazo, o pedido é cancelado e a resposta é `Falha::Demorou`.

`texto_do_pdf` devolve as primeiras letras do que está escrito, ou `None` em um PDF que só tem imagem.

Um app quase nunca usa este pacote direto. Para abrir qualquer arquivo como imagem, use o `rookery-preview`.
