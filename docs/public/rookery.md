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

# Começar um app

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

E o `main.rs` liga as peças, abre a janela e põe o `Palco` na raiz:

```no_run
use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Aspecto, Chao, Icone, Palco, Vazio, acompanhar_sistema, iniciar, trocar_aspecto,
};

struct Tela;

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Chao::novo(|tema| tema.background.panel))
            .child(Vazio::novo(
                Icone::Importar,
                "Nada aqui ainda",
                "Solte um arquivo.",
            ))
    }
}

pub fn abrir(cx: &mut App) {
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    trocar_aspecto(cx, Aspecto::DoSistema);
    let abertura = cx.open_window(WindowOptions::default(), |janela, cx| {
        acompanhar_sistema(janela, cx);
        let tela = cx.new(|_| Tela);
        cx.new(|cx| Palco::novo(tela, janela, cx))
    });
    cx.spawn(async move |cx| {
        let aberta = abertura.await;
        cx.update(|cx| match aberta {
            Ok(_) => cx.activate(true),
            Err(erro) => {
                eprintln!("{erro}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(abrir);
}
```

`open_window` devolve uma `Task`. Enquanto ela não termina, a janela ainda não existe: jogar a `Task` fora cancela o pedido, e o app abre sem janela e sem erro. Por isso o exemplo espera por ela dentro de `spawn`, e `detach` deixa a espera seguir sozinha.

`QuitMode::LastWindowClosed` fecha o app junto com a última janela. Sem ele, o app continua aberto no Dock, como é o costume no macOS.

Este exemplo está em `rookery/examples/start.rs`, e um teste confere se a janela abre. O próximo passo é o guia `exemplo.md`: um app inteiro, com biblioteca, busca, mosaico e prévia.
