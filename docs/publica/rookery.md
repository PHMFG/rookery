A base dos apps by ph, em uma dependência só. Cada parte é ligada por nome.

```toml
[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery" }
```

| Parte | O que traz |
| :- | :- |
| `store` | A biblioteca: guarda, organiza, desfaz, copia e conserta |
| `preview` | Qualquer arquivo como imagem, para mostrar um item grande |
| `search` | A busca por palavras, filtros e significado, com o cliente do indexador. O modelo fica em um programa à parte, o `rookery-indexer` |
| `ui` | As cores, as peças da interface e o mosaico |
| `update` | A atualização com um botão |
| `report` | O relato de quedas, só no Mac |
| `cli` | O que as linhas de comando têm em comum. Não vem ligada |

Uma linha de comando não precisa da interface. Ela liga só o que usa:

```toml
rookery = { git = "https://github.com/PHMFG/rookery", default-features = false, features = ["cli", "search"] }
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
[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery" }
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", features = ["font-kit", "runtime_shaders"] }

[profile.release]
lto = "fat"
codegen-units = 1
strip = "debuginfo"
```

E o `main.rs` liga as peças, abre a janela e põe o `Palco` na raiz:

```no_run
use gpui::{App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowOptions, div};
use rookery::tokens::{Marca, Modo};
use rookery::ui::{Chao, Icone, Palco, Vazio, iniciar};

struct Tela;

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Chao::novo(|tema| tema.fundo.painel))
            .child(Vazio::novo(Icone::Importar, "Nada aqui ainda", "Solte um arquivo."))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        iniciar(cx, Marca::NEUTRA, Modo::Claro).expect("as fontes vêm no pacote");
        let abriu = cx.open_window(WindowOptions::default(), |janela, cx| {
            let tela = cx.new(|_| Tela);
            cx.new(|cx| Palco::novo(tela, janela, cx))
        });
        cx.activate(true);
        drop(abriu);
    });
}
```

A `galeria` é o exemplo completo: abre uma biblioteca, procura, mostra o mosaico e acompanha o que outros apps gravam.
