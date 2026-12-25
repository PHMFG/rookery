---
name: rookery
description: Monta apps em Rust para macOS com o Rookery, a base com janela, peças de interface, mosaico, biblioteca de arquivos, pesquisa, linha de comando e atualização. Use quando o projeto depende do pacote `rookery`, ou quando pedirem um app, uma tela ou uma CLI feita com o Rookery.
---

# Montar um app com o Rookery

O Rookery é uma biblioteca em Rust, só para macOS, feita sobre a GPUI. Os nomes das peças e das funções são em inglês: `Button`, `TextField`, `on_click`.

Esta skill é da versão 0.2.0 do Rookery. Se o app usa outra, valem os guias que vêm com a dependência dele.

## Como trabalhar

1. Crie os arquivos de "Começar um app", mais abaixo, e rode `cargo check`. A primeira vez demora alguns minutos.
2. Ache a pasta dos guias. Eles vêm junto com a dependência, na mesma versão que o app usa:

   ```bash
   cargo metadata --format-version 1 | grep -o '[^"]*/rookery/Cargo.toml' | head -1 | sed 's|rookery/Cargo.toml|docs/publica|'
   ```

3. Leia `example.md` inteiro. É um app completo, com leitura e gravação fora da linha da tela, busca, mosaico, prévia e lixeira. Parta dele quando o pedido for parecido.
4. Antes de usar uma parte, leia inteiro o guia dela, na tabela abaixo.
5. Para conferir um nome, um tipo ou a lista de um `enum`, abra `referencia/` com o mesmo nome do guia, como `referencia/ui.md`. Ela sai do código e traz os nomes públicos com os tipos. Não invente nome de função.
6. Rode `cargo check` a cada parte pronta, e não só no fim.
7. Teste o que a pessoa faz na tela e olhe uma foto de cada tela, no claro e no escuro. Compilar não prova que a tela está certa. O guia `testing.md` traz o código pronto.

Sem a dependência baixada, leia os mesmos guias em https://github.com/PHMFG/rookery/tree/v0.2.0/docs/publica.

## Os guias

| Guia | O que tem |
| :- | :- |
| `example.md` | Um app inteiro, em um arquivo: guarda uma pasta de fotos, procura, mostra o mosaico, abre a prévia e manda para a lixeira com volta. |
| `ui.md` | As peças da interface e o mosaico. Este pacote não lê banco nem disco: quem entrega os dados é o app. |
| `tokens.md` | Cores, raios, espaços, tempos e estilos de texto da família by ph. |
| `gallery.md` | Mostra as peças do Rookery funcionando juntas e mede a memória e a velocidade. |
| `store.md` | Guarda os arquivos da biblioteca, organiza, procura, desfaz, copia, confere e conserta. |
| `search.md` | Entende o que a pessoa escreve no campo de busca e junta palavras, filtros e significado. |
| `indexer.md` | Pesquisa por significado: "gatos" acha a foto de um gato que se chama `IMG_0042.png`. |
| `preview.md` | Abre como imagem quase qualquer arquivo: foto, vídeo, modelo 3D, PDF e fonte. |
| `cli.md` | O que as linhas de comando dos apps têm em comum, e o programa `rookery`, que cuida da biblioteca. |
| `testing.md` | Como testar um app sem abrir janela: apertar as teclas, ler o que está na tela e tirar uma foto. |
| `update.md` | Procura uma versão nova do app no GitHub, baixa, confere quem assinou, troca o `.app` e abre a versão nova. |
| `report.md` | Guarda, no próprio Mac, o ponto em que um app caiu. Nada é enviado. |
| `macos.md` | O único pacote que chama o macOS por conta própria com `unsafe`. Tudo o que precisa dele fica aqui, para ser fácil de revisar. Os outros pacotes proíbem `unsafe`. |

Nos guias, cada pacote aparece com o próprio nome. No app, tudo vem por `rookery`: `rookery_ui::Button` vira `rookery::ui::Button`, e `rookery_store::Library` vira `rookery::store::Library`.

Nos exemplos, uma linha que começa com `# ` faz parte do código. Ao copiar, tire o `# `.

## O pacote `rookery`

A base dos apps by ph, em uma dependência só. Cada parte é ligada por nome.

```toml
[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.2.0" }
```

| Parte | O que traz |
| :- | :- |
| `store` | A biblioteca: guarda, organiza, desfaz, copia e conserta |
| `preview` | Qualquer arquivo como imagem, para mostrar um item grande |
| `search` | A busca por palavras, filtros e significado, com o cliente do indexador. O modelo fica em um programa à parte, o `rookery-indexer` |
| `ui` | As cores, as peças da interface e o mosaico |
| `update` | A atualização com um botão |
| `report` | O relato de quedas, só no Mac |
| `cli` | O que as linhas de comando têm em comum, e as funções que escrevem número, tamanho e plural em português, que servem também na tela. Não vem ligada |

Uma linha de comando não precisa da interface. Ela liga só o que usa:

```toml
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.2.0", default-features = false, features = ["cli", "search"] }
```

### Começar um app

Um app com janela pede três arquivos. O `rust-toolchain.toml` usa a mesma versão do Rust que esta base:

```toml
[toolchain]
channel = "1.100.1"
components = ["rustfmt", "clippy"]
```

O `Cargo.toml` traz o Rookery e a GPUI, na versão exata que ele usa. Duas versões da GPUI no mesmo app não conversam. O perfil de publicação também precisa ser repetido, porque o Cargo não herda o de uma dependência:

```toml
[package]
name = "meu-app"
version = "0.1.0"
edition = "2024"

[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.2.0" }
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", features = ["font-kit", "runtime_shaders"] }

[profile.release]
lto = "fat"
codegen-units = 1
strip = "debuginfo"
```

E o `main.rs` liga as peças, abre a janela e põe o `Stage` na raiz:

```rust
use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Appearance, Backdrop, EmptyState, Icon, Stage, follow_system, init, set_appearance,
};

struct Screen;

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(EmptyState::new(
                Icon::Import,
                "Nada aqui ainda",
                "Solte um arquivo.",
            ))
    }
}

pub fn open(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_appearance(cx, Appearance::System);
    let opening = cx.open_window(WindowOptions::default(), |window, cx| {
        follow_system(window, cx);
        let screen = cx.new(|_| Screen);
        cx.new(|cx| Stage::new(screen, window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{error}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(open);
}
```

`open_window` devolve uma `Task`. Enquanto ela não termina, a janela ainda não existe: jogar a `Task` fora cancela o pedido, e o app abre sem janela e sem erro. Por isso o exemplo espera por ela dentro de `spawn`, e `detach` deixa a espera seguir sozinha.

`QuitMode::LastWindowClosed` fecha o app junto com a última janela. Sem ele, o app continua aberto no Dock, como é o costume no macOS.

Este exemplo está em `rookery/examples/start.rs`, e um teste confere se a janela abre. O próximo passo é o guia `example.md`: um app inteiro, com biblioteca, busca, mosaico e prévia.
