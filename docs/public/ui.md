As peças da interface e o mosaico. Este pacote não lê banco nem disco: quem entrega os dados é o app.

# Começar

`init` guarda as fontes, os atalhos e as cores do app. Chame uma vez, antes de abrir a janela. As cores vêm da `Brand`, e as peças nunca escrevem uma cor na tela.

```no_run
use gpui::App;
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{Glyph, init, set_glyph, set_color_mode};

fn abrir(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_glyph(
        cx,
        Glyph::new([0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
    );
    set_color_mode(cx, ColorMode::Dark);
}
```

# Claro e escuro

`init` recebe um modo fixo. Para seguir o macOS, escolha `Appearance::System` antes de abrir a janela e chame `follow_system` em cada janela que o app abrir:

```no_run
use gpui::{App, AppContext, Context, IntoElement, Render, Window, WindowOptions};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{
    Appearance, Stage, SegmentedControl, follow_system, init, set_appearance,
};

const ASPECTOS: [(&str, Appearance); 3] = [
    ("Automático", Appearance::System),
    ("Claro", Appearance::Light),
    ("Escuro", Appearance::Dark),
];

struct Tela {
    aspecto: usize,
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let escolher = cx.processor(|tela: &mut Self, escolhido: usize, _, cx| {
            tela.aspecto = escolhido;
            set_appearance(cx, ASPECTOS[escolhido].1);
            cx.notify();
        });
        ASPECTOS
            .into_iter()
            .fold(SegmentedControl::new("tema", "Tema", self.aspecto), |tema, (nome, _)| {
                tema.option(nome)
            })
            .on_choose(escolher)
    }
}

fn abrir(aspecto: usize, cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_appearance(cx, ASPECTOS[aspecto].1);
    cx.open_window(WindowOptions::default(), move |janela, cx| {
        follow_system(janela, cx);
        let tela = cx.new(|_| Tela { aspecto });
        cx.new(|cx| Stage::new(tela, janela, cx))
    })
    .detach();
}
```

- **Sem piscar:** `set_appearance` antes de `open_window` faz a janela já nascer no modo certo.
- **Na hora:** quando o macOS troca, o app troca também, sem reiniciar. Se ele estiver na frente e a tela estiver em um `Stage`, a troca é o Anoitecer. Atrás de outro app, a cor muda de uma vez.
- **Escolha da pessoa:** `Appearance::Light` e `Appearance::Dark` valem até a próxima escolha, mesmo que o macOS troque. Depois do primeiro `set_appearance`, `set_color_mode` faz o mesmo com um `ColorMode`. O Rookery não guarda a escolha: grave no app e passe de novo ao abrir.
- **Sem `follow_system`:** o app abre no modo do macOS e não muda mais. Em um modo fixo, a chamada não faz nada, então pode ficar sempre.
- **O que é do macOS:** depois de `set_appearance`, a borda da janela e os painéis de abrir e guardar seguem o modo do app.
- **App que já seguia o macOS por conta própria:** com `observe_window_appearance` e `set_color_mode`, ele continua funcionando. Para passar para o `Appearance`, tire esse código e ponha as duas chamadas do exemplo. Não use os dois juntos: o `set_color_mode` do código antigo contaria como escolha da pessoa, e o app pararia no modo atual.

# Dois jeitos de usar

- **Peça simples:** você cria a cada desenho e passa o estado. O app guarda o valor e troca quando a peça avisa. São `Button`, `IconButton`, `Switch`, `SettingRow`, `Checkbox`, `SegmentedControl`, `Tabs`, `Slider`, `Meter`, `ColorSwatch`, `Palette`, `TagChip`, `NavItem`, `PropertyRow`, `Breadcrumbs`, `ProgressBar`, `ScrollBar`, `PlaceholderCard`, `ItemCard`, `DropArea`, `EmptyState`, `WindowFrame`, `Plate`, `Backdrop`, `Branch`, `AnimatedList`, `Label`, `Divider`, `GroupTitle` e `FloatingSurface`.
- **Peça que lembra:** você cria uma vez com `cx.new` e guarda a `Entity`. Ela avisa por evento. São `TextField`, `SuggestField`, `TextArea`, `NumberField`, `SearchBox`, `Select`, `PopupMenu`, `Dialog`, `Notices`, `Preview`, `ImageViewer`, `Stage` e `Mosaic`.

O aviso de uma peça chega fora da tela. Para mudar a tela dentro dele, use um destes, conforme o que o aviso entrega:

| O aviso recebe | Exemplo | Use |
| :- | :- | :- |
| Uma referência, a janela e o contexto | `on_click`, `on_drop`, `on_receive` | `cx.listener(\|tela, evento, janela, cx\| ...)` |
| Um valor, a janela e o contexto | `on_toggle`, `on_change` | `cx.processor(\|tela, value, janela, cx\| ...)` |
| Só a janela e o contexto | `offer`, `on_collapse`, `on_remove` | `cx.weak_entity()` antes, e `tela.update(cx, ...)` dentro |

Toda peça que responde a uma ação tem papel e nome para o leitor de tela, entra na ordem do Tab e mostra o anel quando o foco chega pelo teclado. Uma peça desativada pede o motivo, que aparece na dica.

`theme`, da característica `ThemeExt`, entrega as cores do modo atual em qualquer `App` ou `Context`, e `to_hsla` converte uma `Color` para a tela. São para o app desenhar algo dele sem escrever cor.

# Botões e escolhas

```no_run
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Button, IconButton, SwitchState, Emphasis, State, Icon, SettingRow, SegmentedControl,
};

struct Ajustes {
    som: SwitchState,
    vista: usize,
    favorito: State,
}

impl Render for Ajustes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Button::new("importar", "Importar")
                    .emphasis(Emphasis::Primary)
                    .icon(Icon::Import)
                    .on_click(|_, _, _| {}),
            )
            .child(Button::new("exportar", "Exportar").disabled("Escolha um item antes"))
            .child(
                IconButton::new("favorito", Icon::Star, "Favorito")
                    .shortcut("⌘D")
                    .state(self.favorito),
            )
            .child(
                SettingRow::new("som", "Som ao importar", self.som)
                    .help("Toca quando termina.")
                    .on_toggle(cx.processor(|ajustes, nova, _, cx| {
                        ajustes.som = nova;
                        cx.notify();
                    })),
            )
            .child(
                SegmentedControl::new("vista", "Vista", self.vista)
                    .option_with_icon(Icon::Mosaic, "Mosaico")
                    .option_with_icon(Icon::List, "Lista")
                    .on_choose(cx.processor(|ajustes, nova, _, cx| {
                        ajustes.vista = nova;
                        cx.notify();
                    })),
            )
    }
}
```

`SegmentedControl` recebe cada `option`, e `Tabs`, cada `tab`. Os dois são uma parada só do Tab, e as setas trocam a escolha. `Switch` é a chave sozinha, e `Checkbox` é a caixa com três estados: vazia, parcial e marcada, que avisa por `on_toggle`. `SwitchState::toggled` e `CheckState::next` dizem o valor depois do clique.

| Para mudar | Função |
| :- | :- |
| O botão grande ou comum | `Button::size` |
| O ícone preenchido, para um estado ligado | `Icon::filled` |
| A explicação ao parar o mouse em algo do app | `Tooltip::on_hover`, com `Tooltip::delay` no `tooltip_show_delay` |
| Uma etiqueta que a pessoa tira | `TagChip::on_remove` |
| O caminho até a pasta atual | `Breadcrumbs::ancestor`, uma vez para cada pasta |

`Slider` segue a mão, sem animação. `step` diz de quanto em quanto ele anda, `describe` escreve o valor para a dica e para o leitor de tela, e `on_change` avisa durante o arraste. As setas andam um passo, com shift dez, e Home e End vão às pontas. `Meter` tem cinco células e serve para a nota e para a semelhança: com `on_change`, clique, setas e números mudam o valor; sem ele, só mostra.

```no_run
use gpui::{IntoElement, ParentElement, div};
use rookery_tokens::Color;
use rookery_ui::{ColorSwatch, Slider, Meter, Palette};

fn detalhes(colunas: f32, nota: u8) -> impl IntoElement {
    div()
        .child(
            Slider::new("colunas", "Tamanho das miniaturas", colunas, 120.0..=320.0)
                .step(10.0)
                .describe(|pontos| format!("{pontos:.0} pontos"))
                .on_change(|novo, _, _| println!("{novo}")),
        )
        .child(Meter::new("nota", "Nota", nota).on_change(|nova, _, _| println!("{nova}")))
        .child(Palette::new("paleta", [Color::hex(0x3A5F8A), Color::hex(0xE8D5B0)]))
        .child(ColorSwatch::new("fundo", Color::hex(0x3A5F8A)))
}
```

Clicar em uma cor da `Palette` ou na `ColorSwatch` copia o código dela.

# Texto

`TextField` cuida de cursor, seleção com mouse e teclado, acentos por composição, copiar, recortar, colar, desfazer e refazer. Texto colado com várias linhas vira uma linha só. O nome do `TextField` é para o leitor de tela e não aparece: escreva o rótulo ao lado, ou use `placeholder`. `set_text` não avisa com `Changed`. O erro de `show_error` fica até o app passar `None`.

```no_run
use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{SearchBox, TextField, NumberField, TextFieldEvent, SearchBoxMode, Searched, Select};

struct Formulario {
    nome: Entity<TextField>,
    colunas: Entity<NumberField>,
    busca: Entity<SearchBox>,
    ordem: Entity<Select>,
}

impl Formulario {
    fn novo(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let nome = cx.new(|cx| TextField::new("Nome", cx).placeholder("Nome da pasta", cx));
        cx.subscribe(&nome, |_, nome, evento, cx| {
            if matches!(evento, TextFieldEvent::Confirmed) && nome.read(cx).text(cx).is_empty() {
                nome.update(cx, |nome, cx| {
                    nome.show_error(Some("Escreva um nome.".into()), cx);
                });
            }
        })
        .detach();
        let busca = cx.new(|cx| SearchBox::new("Buscar na biblioteca", cx));
        cx.subscribe(&busca, |_, _, procurou: &Searched, _| match procurou.mode {
            SearchBoxMode::Text => println!("palavras: {}", procurou.text),
            SearchBoxMode::Smart => println!("sentido: {}", procurou.text),
        })
        .detach();
        Self {
            nome,
            colunas: cx.new(|cx| NumberField::new("Colunas", 4, 1..=9, janela, cx)),
            busca,
            ordem: cx.new(|cx| Select::new("Ordem", ["Nome", "Data"], cx)),
        }
    }
}
```

`NumberField` avisa com `NumberChanged`, e `Select` avisa com `Chosen`.

| Para mudar ou ler | Função |
| :- | :- |
| O texto do campo | `TextField::with_text` ao criar, `set_text` depois |
| Tudo escolhido, pronto para escrever por cima | `select_all` |
| O número | `number`, `set_number` |
| A opção do seletor | `chosen`, `choose` |
| Desligar e dizer o motivo | `disable`, `enable` |

`TextArea` é o campo de várias linhas, com as mesmas funções do `TextField`. Enter quebra a linha, ⌘Enter confirma, e as setas sobem e descem pela tela. Ela cresce com o texto entre o mínimo e o máximo de `rows`; depois disso, rola.

`SuggestField` é o `TextField` com uma lista embaixo. A pessoa escreve sem perder o cursor, e pode escolher o que já existe ou confirmar um texto novo. Use quando há opções demais para um `Select`, como cidades ou assuntos.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{SuggestField, SuggestFieldEvent, SuggestionQuery, Suggestion};

struct Cidade {
    chave: u32,
    nome: String,
    visitas: u64,
}

struct Roteiro {
    destino: Entity<SuggestField<u32>>,
    cidades: Arc<[Cidade]>,
}

impl Roteiro {
    fn novo(cidades: Arc<[Cidade]>, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let destino = cx.new(|cx| SuggestField::new("Destino", janela, cx));
        cx.subscribe(&destino, |roteiro, _, evento, cx| match evento {
            SuggestFieldEvent::Changed(pedido) => roteiro.procurar(pedido.clone(), cx),
            SuggestFieldEvent::Chosen(chave) => println!("cidade {chave}"),
            SuggestFieldEvent::Confirmed(nome) => println!("cidade nova: {nome}"),
        })
        .detach();
        Self { destino, cidades }
    }

    fn procurar(&mut self, pedido: SuggestionQuery, cx: &mut Context<Self>) {
        let (cidades, procurado) = (self.cidades.clone(), pedido.clone());
        let busca = cx.background_spawn(async move { parecidas(&cidades, procurado.text()) });
        cx.spawn(async move |roteiro, cx| {
            let achadas = busca.await;
            roteiro.update(cx, |roteiro, cx| {
                roteiro
                    .destino
                    .update(cx, |destino, cx| destino.suggest(&pedido, achadas, cx));
            })
        })
        .detach();
    }
}

fn parecidas(cidades: &[Cidade], texto: &str) -> Vec<Suggestion<u32>> {
    let texto = texto.trim().to_lowercase();
    cidades
        .iter()
        .filter(|cidade| !texto.is_empty() && cidade.nome.to_lowercase().starts_with(&texto))
        .map(|cidade| Suggestion::new(cidade.chave, cidade.nome.clone()).number(cidade.visitas))
        .collect()
}
```

- **Responda a todo `Changed`,** mesmo sem nada achado. Até a resposta chegar, a lista mostra as opções de antes. Uma lista vazia fecha.
- **Resposta atrasada:** devolva as opções com o `SuggestionQuery` que chegou. A peça recusa sozinha a resposta de um texto antigo, e a que chega depois de Esc.
- **Ordem:** a lista mostra as opções na ordem em que você entrega, oito por vez.
- **Chave:** é o seu identificador da opção, e volta em `Chosen`. Se a lista mudar enquanto a pessoa escolhe, o destaque e o clique continuam na mesma opção.
- **Depois de escolher,** o nome da opção fica no campo. Para juntar várias, chame `set_text("")` ao receber `Chosen` e mostre as escolhidas em uma `AnimatedList` de `TagChip`.
- **Teclado:** ↑ e ↓ andam na lista, Enter escolhe, Esc fecha só a lista. Sem opção em destaque, Enter confirma o texto escrito.

`Label` é o texto que não se edita. `truncated` tira o fim quando não cabe, `truncated_middle` guarda o fim do nome, `silent` tira o texto do leitor de tela, para um rótulo que a peça ao lado já diz, `color` troca a cor, como em `color(cx.theme().text.weak)`, e `id` serve quando dois textos iguais ficam lado a lado.

A `SearchBox` de texto avisa a cada letra. A inteligente espera a pessoa parar de escrever. O botão que troca entre as duas aparece sempre: sem o modelo instalado, trate os dois modos como texto.

O atalho ⌘F só funciona se a tela responder à ação `actions::Find` com `SearchBox::focus`. Um atalho chega a quem tem o foco. Para ele valer logo ao abrir, crie um `cx.focus_handle()`, ponha na raiz da tela com `track_focus` e dê o foco a ele ao abrir a janela, como no guia `placeholder.md`.

# O que flutua

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Notice, Notices, Button, IconButton, MenuAnchor, Dialog, MenuEntry, Icon, MenuCommand, PopupMenu,
    Intent, DialogAnswer,
};

struct Barra {
    menu: Entity<PopupMenu>,
    apagar: Entity<Dialog>,
    avisos: Entity<Notices>,
}

impl Barra {
    fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let apagar = cx.new(|cx| {
            Dialog::new("Apagar 3 itens?", "Não dá para desfazer.", "Apagar", cx)
                .intent(Intent::Destructive)
        });
        cx.subscribe_in(&apagar, janela, |barra, _, resposta, janela, cx| {
            if matches!(resposta, DialogAnswer::Confirmed) {
                let aviso = Notice::new("3 itens apagados.").offer("Desfazer", |_, _| {});
                barra
                    .avisos
                    .update(cx, |avisos, cx| avisos.show(aviso, janela, cx));
            }
        })
        .detach();
        let pedir = apagar.clone();
        let entradas: [MenuEntry; 3] = [
            MenuCommand::new("Mover para")
                .submenu([MenuCommand::new("Viagens").on_choose(|_, _| {}).into()])
                .into(),
            MenuEntry::Divider,
            MenuCommand::new("Apagar")
                .icon(Icon::Trash)
                .intent(Intent::Destructive)
                .on_choose(move |janela, cx| {
                    pedir.update(cx, |dialogo, cx| dialogo.open(janela, cx));
                })
                .into(),
        ];
        Self {
            menu: cx.new(|cx| PopupMenu::new("Ações do item", entradas, cx)),
            apagar,
            avisos: cx.new(Notices::new),
        }
    }
}

impl Render for Barra {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let gatilho = IconButton::new("mais", Icon::Options, "Mais ações")
            .on_click(PopupMenu::toggler(&self.menu));
        div()
            .child(MenuAnchor::new(gatilho, &self.menu))
            .child(self.apagar.clone())
            .child(self.avisos.clone())
    }
}
```

- **Menu:** `checked` põe o sinal de escolhido, e `set_entries` muda a lista. Setas andam, Enter escolhe, a primeira letra leva ao item, Esc fecha um nível de cada vez. `PopupMenu::open_at` abre em um ponto, para o botão direito. Ao fechar, `is_open` já responde `false`, o foco volta e a ação roda na hora; só a imagem demora um terço de segundo para se desfazer, sem receber clique nem tecla. Por isso, deixe a `Entity<PopupMenu>` sempre na tela, e não só enquanto `is_open` for verdadeiro.
- **Diálogo:** prende o foco enquanto está aberto e devolve ao fechar. Com `Intent::Destructive`, começa no Cancelar, e Enter em um campo não confirma. `Dialog::content` recebe um campo.
- **Pergunta que muda:** o texto do `Dialog` não troca depois de criado. Para "Apagar 3 itens?" com o número certo, crie o diálogo na hora de perguntar.
- **Desfazer no aviso:** chame a função contrária com os mesmos itens, como mostra o guia `placeholder.md`. Voltar "a última mudança" pode voltar outra, feita depois.
- **Aviso:** o comum some em 5 segundos, e o que oferece uma ação, em 10. O tempo para com o mouse em cima ou o foco dentro. `Notice::progress` fica até o app trocar ou chamar `close`. O leitor de tela diz cada aviso uma vez, com o nome da ação oferecida. Do andamento, ele diz só o primeiro passo. `Notice::error` interrompe a fala que estiver no meio.

# Teclas prontas

`init` liga estas teclas. Cada uma chega como uma ação do módulo `actions` a quem tem o foco e, se ninguém responder, sobe até a raiz da tela. Para tratar uma no app, use `on_action` em um elemento que tenha o foco dentro dele.

| Ação | Tecla | Quem já responde |
| :- | :- | :- |
| `Close` | Esc | `PopupMenu`, `Dialog`, `Preview`, `Select`, `SearchBox`, a `WindowFrame` com algo por cima, o `SuggestField` com a lista aberta, e o `Mosaic` com itens escolhidos |
| `Find` | ⌘F | Ninguém: o app chama `SearchBox::focus` |
| `FocusNext`, `FocusPrevious` | Tab, shift Tab | O Rookery, que leva o foco à peça seguinte ou à anterior |
| `Confirm` | Enter no `TextField`, ⌘Enter na `TextArea` | O campo, que avisa com `TextFieldEvent::Confirmed`, e o `Dialog` em volta dele. No `SuggestField`, o aviso é `SuggestFieldEvent::Confirmed`; com uma opção em destaque, o Enter só escolhe a opção, e o `Dialog` não confirma |
| `SelectAll` | ⌘A em um campo ou no mosaico | O campo ou o mosaico |
| `CopyText`, `CutText`, `PasteText` | ⌘C, ⌘X, ⌘V em um campo | O campo |
| `Undo`, `Redo` | ⌘Z, shift ⌘Z em um campo | O campo |

Fora de um campo, as teclas das três últimas linhas ficam livres para o app ligar às ações dele, menos o ⌘A no mosaico.

# Moldura da janela

```no_run
use gpui::{IntoElement, div};
use rookery_ui::{
    IconButton, State, Icon, NavItem, WindowFrame, Host, Plate, Overlay, PropertyRow,
};

fn janela(por_cima: Overlay) -> impl IntoElement {
    let placa = Plate::new("exemplo")
        .action(IconButton::new("novo", Icon::Plus, "Novo").on(Host::Plate));
    WindowFrame::new(placa, div())
        .in_sidebar(
            NavItem::new("tudo", Icon::Library, "Tudo")
                .count("300")
                .state(State::Active)
                .on_receive(|itens, _, _| println!("{} itens", itens.0.len())),
        )
        .inspector(PropertyRow::new("formato", "Formato", "PNG"))
        .overlay(por_cima)
        .on_collapse(|_, _| {})
}
```

`action` põe os botões da placa embaixo, na linha do nome. `in_corner` põe um no canto de cima, na linha dos três botões da janela, que é o lugar de recolher a barra. Na janela compacta, a placa tem uma linha só, e o botão do canto fica no fim dela.

Quando a barra se recolhe, a placa vai junto, e o botão some com ela. Enquanto a placa não aparece, mostre o mesmo botão nas ferramentas. O que ele muda depende da largura: em janela estreita ou compacta, `overlay`; nas outras, `sidebar_column`.

```no_run
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    div,
};
use rookery_ui::{
    IconButton, ColumnState, Icon, NavItem, WindowFrame, Host, Plate, Overlay, Breakpoint, actions,
};

struct Tela {
    foco: FocusHandle,
    lateral: ColumnState,
    por_cima: Overlay,
}

impl Tela {
    fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(janela, cx);
        cx.on_focus_lost(janela, |tela, janela, cx| tela.foco.focus(janela, cx))
            .detach();
        Self {
            foco,
            lateral: ColumnState::Open,
            por_cima: Overlay::Nothing,
        }
    }

    fn placa_a_vista(&self, quebra: Breakpoint) -> bool {
        match quebra {
            Breakpoint::Compact => true,
            Breakpoint::Narrow => self.por_cima == Overlay::Sidebar,
            Breakpoint::Medium | Breakpoint::Wide => self.lateral == ColumnState::Open,
        }
    }

    fn recolher(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        match Breakpoint::from_width(janela.viewport_size().width) {
            Breakpoint::Compact | Breakpoint::Narrow => {
                self.por_cima = match self.por_cima {
                    Overlay::Sidebar => Overlay::Nothing,
                    Overlay::Nothing | Overlay::Inspector => Overlay::Sidebar,
                };
            }
            Breakpoint::Medium | Breakpoint::Wide => {
                self.lateral = match self.lateral {
                    ColumnState::Open => ColumnState::Collapsed,
                    ColumnState::Collapsed => ColumnState::Open,
                };
            }
        }
        cx.notify();
    }

    fn fechar(&mut self, cx: &mut Context<Self>) {
        self.por_cima = Overlay::Nothing;
        cx.notify();
    }
}

impl Render for Tela {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quebra = Breakpoint::from_width(janela.viewport_size().width);
        let botao = IconButton::new("barra", Icon::Sidebar, "Barra lateral")
            .on_click(cx.listener(|tela, _, janela, cx| tela.recolher(janela, cx)));
        let placa = Plate::new("exemplo");
        let moldura = if self.placa_a_vista(quebra) {
            WindowFrame::new(placa.in_corner(botao.on(Host::Plate)), div())
        } else {
            WindowFrame::new(placa, div()).tool(botao)
        };
        let tela = cx.weak_entity();
        let moldura = moldura
            .in_sidebar(NavItem::new("tudo", Icon::Library, "Tudo"))
            .sidebar_column(self.lateral)
            .overlay(self.por_cima)
            .on_collapse(move |_, cx| {
                let _a_tela_fechou = tela.update(cx, |tela, cx| tela.fechar(cx));
            });
        div()
            .size_full()
            .track_focus(&self.foco)
            .on_action(cx.listener(|tela, _: &actions::Close, _, cx| tela.fechar(cx)))
            .child(moldura)
    }
}
```

Hoje, quem abre a barra pelo teclado perde o foco, porque o botão muda de lugar, e o Esc não chega à `WindowFrame`. Por isso o exemplo faz duas coisas: devolve o foco à raiz com `on_focus_lost` e trata `actions::Close` ali. Uma sem a outra não basta.

A moldura guarda o lugar dos três botões da janela, e eles ficam por cima da placa. Para isso, a barra de título precisa ser transparente. Com `WindowOptions::default()`, aparece a barra do macOS e sobra um buraco:

```no_run
use gpui::{TitlebarOptions, WindowOptions, point, px};

fn opcoes_da_janela() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("exemplo".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.0), px(15.0))),
        }),
        ..WindowOptions::default()
    }
}
```

Com um botão no canto da placa, use 19 no lugar de 15: o meio dos botões da janela fica na altura do meio dele.

`sidebar_column` e `inspector_column` recebem uma `ColumnState`, aberta ou recolhida, para um botão do app esconder a coluna em janela larga. A borda do painel desliza até o novo lugar. `Branch` guarda as pastas de dentro: com a `Fold` aberta, elas descem abaixo da pasta, e com ela fechada, somem.

`in_sidebar` e `tool` somam: chame uma vez para cada peça. `inspector` guarda só a última chamada: junte tudo em um `div`. `tool` põe a busca e os botões no topo do painel, e `level` recua uma pasta dentro da outra. São dois recuos: a partir do terceiro nível, as pastas ficam alinhadas com as do segundo.

A moldura pinta o próprio fundo, e a janela é arrastada pela `Plate`. Ela se arruma pela largura da janela. Abaixo de 1120, o inspetor sai. Abaixo de 800, a barra também. Abaixo de 560, a placa vai para o topo. O que saiu volta por cima do painel com `overlay`, que recebe `Overlay::Sidebar`, `Overlay::Inspector` ou `Overlay::Nothing`, e Esc ou um clique fora chama `on_collapse`. `Breakpoint::from_width` recebe a largura da janela e responde `Compact`, `Narrow`, `Medium` ou `Wide`.

# Mosaico

O mosaico pede as imagens por um `TileSource`. A leitura roda fora da linha que desenha a tela, e só ficam na memória as imagens da tela e as que estão por perto: meia tela do lado para onde a pessoa rola, e bem menos do outro. Com a rolagem parada, sobram as da tela e um terço de tela para cada lado.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, SharedString};
use rookery_tokens::Color;
use rookery_ui::{TileSource, MosaicEvent, Mosaic, Tile};

struct Fotos;

impl TileSource for Fotos {
    fn total(&self) -> usize {
        300
    }

    fn tile(&self, _indice: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: Color::hex(0x3A5F8A),
        }
    }

    fn thumbnail(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }

    fn name(&self, indice: usize) -> String {
        format!("Foto {}", indice + 1)
    }
}

struct Biblioteca {
    mosaico: Entity<Mosaic>,
}

impl Biblioteca {
    fn nova(cx: &mut Context<Self>) -> Self {
        let mosaico = cx.new(|cx| Mosaic::new(Arc::new(Fotos), cx));
        cx.subscribe(&mosaico, |_, mosaico, evento, cx| match evento {
            MosaicEvent::SelectionChanged => {
                println!("{} escolhidos", mosaico.read(cx).selection().len());
            }
            MosaicEvent::Opened(indice) => println!("abrir {indice}"),
            MosaicEvent::PreviewRequested(indice) => println!("prévia de {indice}"),
            MosaicEvent::MenuRequested(_) => println!("menu do item"),
        })
        .detach();
        Self { mosaico }
    }
}
```

- **Escolher:** clique, ⌘ soma ou tira, shift estende, ⌘A pega tudo, Esc limpa. O botão direito escolhe a foto embaixo do mouse antes de avisar com `MenuRequested`, a não ser que ela já esteja entre as escolhidas: aí o menu vale para todas. Arrastar a partir de um vão desenha um retângulo que escolhe tudo o que toca, e passar da borda rola a tela. A `Selection` guarda faixas, então escolher 100 mil itens não pesa.
- **Teclado:** o mosaico é uma parada só do Tab. Setas andam, Home e End vão às pontas, Enter abre, Espaço pede a prévia. Dois cliques também abrem.
- **Arrastar:** dentro do app, quem recebe trata `DraggedItems`, como o `NavItem::on_receive`. Para soltar em outro app, `Mosaic::drag_files` diz os caminhos.
- **Vista:** `set_view` recebe uma `ViewMode`. `Mosaic` guarda a proporção de cada foto, `Grid` põe todas em quadros iguais e `List` dá uma linha a cada item. Na grade, a foto não é deformada: o que passa do quadro é cortado, com o centro à mostra. A troca mantém a seleção e o ponto da rolagem, e voltar para a vista de antes volta ao mesmo lugar. Para lembrar a vista de cada pasta, guarde o que `view` responde. `show_captions` recebe uma `Captions`, `Visible` ou `Hidden`, e põe o nome e o `TileSource::format` embaixo de cada foto. A pinça e `set_column_width` mudam o tamanho das miniaturas, e `column_width` diz o atual.
- **Selo:** `TileSource::badge` escreve sobre a foto o que a pessoa precisa saber antes de abrir, como "3D" ou a duração de um vídeo. O leitor de tela lê o selo depois do nome. Na lista, ele não aparece.
- **Ações:** `with_actions` põe botões no canto da foto, como mostra o exemplo abaixo.
- **Dados na lista:** `show_columns` recebe as colunas que o app escolheu, na ordem. `TileSource::data` diz o texto de cada uma, pela posição da coluna. O exemplo está abaixo.
- **Trocar com movimento:** `rearrange` recebe a lista nova e uma função que diz onde cada item estava; os cartões deslizam até o lugar. `remove` recebe os excluídos e a lista sem eles: as fotos se desfazem e os vizinhos fecham o espaço. `highlight_matches` serve à pesquisa inteligente: cobre de cinza o que não combina e só depois rearruma. Nas três, a lista nova vale na hora, e o clique acerta o item certo durante o movimento. `rearrange` e `remove` mantêm a rolagem, e `highlight_matches` volta ao começo.
- **Esperar:** `show_waiting` mostra cartões vazios no lugar até a próxima `set_source`, e a frase aparece depois de cinco segundos.
- **Abrir:** `photo` entrega a `Photo` de um item que está na tela, com o lugar dela em `origin`, para a `Preview` e para `fly_to`. Depois de trocar a lista, ela só volta a responder quando a tela redesenhar: para usar a `Photo` de um item que vai sair, peça antes.
- **Trocar o que aparece:** `set_source` recebe a lista em um `Arc`, a janela e o contexto, mostra a lista nova, limpa a seleção e mantém a rolagem. Ao mudar de pasta, chame também `scroll_to(0.0)`. `rearrange`, `remove` e `highlight_matches` também limpam a seleção, e as quatro avisam com `SelectionChanged`. Para começar antes de ter o que mostrar, crie o mosaico com um `TileSource` de total zero e chame `show_waiting`. Para guardar a escolha, monte a `Selection` com as posições novas e passe por `set_selection`.
- **Posição:** `reveal` traz um item para a tela. `scroll_offset`, `max_scroll` e `scroll_to` tratam a posição em pontos.
- **Colunas:** `set_column_width` muda a largura mínima, de 120 a 320.
- **Nome:** o leitor de tela lê `TileSource::name`. Sem ele, lê a posição do item.

As ações de um item aparecem com o mouse sobre ele ou, pelo teclado, no item em foco. O mosaico chama a função de novo a cada desenho, então o botão mostra o estado do momento. Ela recebe a posição do item na lista, e a posição muda quando a lista muda. Por isso o exemplo guarda o número de cada foto e só usa a posição para achá-lo:

```no_run
use std::collections::HashSet;
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    TileSource, IconButton, State, MosaicEvent, Icon, MenuCommand, PopupMenu, Mosaic,
};

struct Album {
    menu: Entity<PopupMenu>,
    mosaico: Entity<Mosaic>,
}

impl Album {
    fn novo(
        fotos: Arc<dyn TileSource>,
        numeros: Entity<Vec<u32>>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let favoritos = cx.new(|_| HashSet::new());
        let alvo = cx.new(|_| Vec::new());
        let apagadas = alvo.clone();
        let apagar = MenuCommand::new("Apagar").on_choose(move |_, cx| {
            println!("apagar as fotos {:?}", apagadas.read(cx));
        });
        let menu = cx.new(|cx| PopupMenu::new("Ações do item", [apagar.into()], cx));
        let (marcados, opcoes) = (favoritos.clone(), menu.clone());
        let (na_lista, clicada) = (numeros.clone(), alvo.clone());
        let mosaico = cx.new(|cx| {
            Mosaic::new(fotos, cx).with_actions(move |indice, cx| {
                let Some(foto) = na_lista.read(cx).get(indice).copied() else {
                    return Vec::new();
                };
                let estado = if marcados.read(cx).contains(&foto) {
                    State::Active
                } else {
                    State::Normal
                };
                let (marcados, opcoes, clicada) = (marcados.clone(), opcoes.clone(), clicada.clone());
                vec![
                    IconButton::new("favorito", Icon::Star, "Favorito")
                        .state(estado)
                        .on_click(move |_, _, cx| {
                            marcados.update(cx, |marcados, cx| {
                                if !marcados.remove(&foto) {
                                    marcados.insert(foto);
                                }
                                cx.notify();
                            });
                        }),
                    IconButton::new("mais", Icon::Options, "Mais ações").on_click(
                        move |clique, janela, cx| {
                            let ponto = clique.position();
                            clicada.update(cx, |alvo, _| *alvo = vec![foto]);
                            opcoes.update(cx, |menu, cx| menu.open_at(ponto, janela, cx));
                        },
                    ),
                ]
            })
        });
        cx.observe(&favoritos, |album, _, cx| {
            album.mosaico.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.subscribe_in(&mosaico, janela, move |album, mosaico, evento, janela, cx| {
            if let MosaicEvent::MenuRequested(ponto) = evento {
                let numeros = numeros.read(cx);
                let escolhidas = mosaico.read(cx).selection().indices();
                let escolhidas = escolhidas.filter_map(|indice| numeros.get(indice).copied());
                let escolhidas = escolhidas.collect();
                alvo.update(cx, |alvo, _| *alvo = escolhidas);
                album
                    .menu
                    .update(cx, |menu, cx| menu.open_at(*ponto, janela, cx));
            }
        })
        .detach();
        Self { menu, mosaico }
    }
}

impl Render for Album {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(self.mosaico.clone())
            .child(self.menu.clone())
    }
}
```

- Clicar em uma ação não escolhe nem abre o item. Se ela abrir um menu, diga ao menu qual é o item, como faz "Mais ações". A seleção pode ser outra.
- O segundo clique de um clique duplo só vale para o item do primeiro. Quem clica duas vezes em "Apagar" não apaga o item que tomou o lugar.
- Ao trocar a lista, troque também os números. Um clique que começou na lista antiga não faz nada na nova.
- Tab leva do item às ações dele, e shift Tab volta. Ao fechar o menu ou o diálogo que a ação abriu, o teclado volta para ela. Se o item saiu, volta para o mosaico.
- As ações somem durante a rolagem e não aparecem na lista. Deixe no menu do botão direito tudo o que elas fazem.
- Hoje nenhuma tecla abre o menu do botão direito. Para quem usa o teclado, deixe à vista um botão como "Mais ações": o Tab chega nele, e Enter abre o menu. Na lista, ponha esse botão nas ferramentas da `WindowFrame`.
- Quando a ação muda algo que o botão mostra, avise o mosaico com `cx.notify()`, para ele desenhar de novo.
- Cabem dois ou três botões. Se faltar largura, eles descem para baixo do selo.

Para a lista mostrar os dados dos itens em colunas:

```no_run
use std::sync::Arc;

use gpui::Context;
use rookery_tokens::Color;
use rookery_ui::{TileSource, ListColumn, Mosaic, Tile, ViewMode};

struct Fotos;

impl TileSource for Fotos {
    fn total(&self) -> usize {
        300
    }

    fn tile(&self, _indice: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: Color::hex(0x3A5F8A),
        }
    }

    fn thumbnail(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }

    fn data(&self, _indice: usize, coluna: usize) -> String {
        match coluna {
            0 => "PNG".to_owned(),
            1 => "4032 × 3024".to_owned(),
            _ => String::new(),
        }
    }
}

fn lista(cx: &mut Context<Mosaic>) -> Mosaic {
    let mut mosaico = Mosaic::new(Arc::new(Fotos), cx);
    mosaico.show_columns(
        [
            ListColumn::new("Formato", 56.0),
            ListColumn::new("Medidas", 88.0).number(),
        ],
        cx,
    );
    mosaico.set_view(ViewMode::List, cx);
    mosaico
}
```

- A coluna do nome vem sempre primeiro e fica com a largura que sobra. As outras têm a largura pedida, em pontos.
- `number` encosta o texto na direita, para comparar tamanhos e medidas.
- Quando não cabem todas, as últimas saem primeiro. Ponha as mais importantes no começo.
- O leitor de tela lê o nome da coluna antes de cada dado. Um dado vazio não é lido. A coluna que não coube é lida.
- `data` roda a cada desenho, uma vez por célula à vista. Com um leitor de tela ligado, roda também nas colunas que não couberam. Deixe o texto pronto antes, sem ler o disco ali.
- O tamanho do arquivo só vem na `ItemDetails`, um item de cada vez. Hoje não há leitura em lote, como a dos nomes. Para uma coluna de tamanho, leia as fichas fora da linha que desenha a tela e guarde os textos.
- Com colunas, o `TileSource::format` não aparece sozinho. Sem elas, a lista mostra o nome e o formato.

`Selection` nasce com `none`, `only` ou `from_range`, muda com `add_range` e `remove`, e se lê com `len`, `contains`, `indices` e `ranges`.

`TileLayout::compute` arruma os quadros em colunas sem abrir janela, e `in_range` diz o que aparece entre duas alturas. Servem para testar e para montar outra lista com o mesmo desenho.

# Imagem com zoom

A `Preview` mostra uma foto por cima da tela e fecha. O `ImageViewer` fica dentro da tela, ocupa o espaço que o app der e serve para olhar de perto: mostra a imagem inteira e aproxima até cada ponto dela ocupar um ponto da tela, sem borrar.

```no_run
use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use rookery_ui::{Button, ViewerEvent, Photo, ImagePoint, Attached, ImageViewer};

struct Aberta {
    visor: Entity<ImageViewer>,
    anotando: bool,
}

impl Aberta {
    fn nova(foto: Photo, caminho: PathBuf, cx: &mut Context<Self>) -> Self {
        let notas = cx.new(|_| vec![(ImagePoint { x: 0.5, y: 0.25 }, "O bico é azul")]);
        let presas = notas.clone();
        let visor = cx.new(|cx| {
            let mut visor = ImageViewer::new(cx).attach(move |cx| {
                let notas = presas.read(cx).iter().enumerate();
                notas
                    .map(|(indice, (ponto, texto))| {
                        let texto = *texto;
                        let marca = Button::new(("nota", indice), format!("{}", indice + 1))
                            .on_click(move |_, _, _| println!("{texto}"));
                        Attached::new(*ponto, marca)
                    })
                    .collect()
            });
            let abrir = move || Some(rookery_preview::open(&caminho, 2048).ok()?.image);
            visor.show(foto, abrir, cx);
            visor
        });
        cx.observe(&visor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&visor, move |aberta, visor, evento, cx| match evento {
            ViewerEvent::Clicked(ponto) => {
                if std::mem::take(&mut aberta.anotando) {
                    notas.update(cx, |notas, _| notas.push((*ponto, "Nota nova")));
                    visor.update(cx, |_, cx| cx.notify());
                }
            }
            ViewerEvent::FailedToOpen => println!("a imagem não abriu"),
        })
        .detach();
        Self {
            visor,
            anotando: false,
        }
    }
}

impl Render for Aberta {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let anotar = Button::new("anotar", "Anotar")
            .on_click(cx.listener(|aberta, _, _, _| aberta.anotando = true));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(anotar)
            .child(div().w(px(96.0)).child(ImageViewer::zoom_slider(&self.visor, cx)))
            .child(div().flex_1().min_h_0().child(self.visor.clone()))
    }
}
```

Para abrir no `ImageViewer` uma foto do mosaico, dê a ele a `Photo` do item e o foco, e devolva o foco ao fechar:

```no_run
use std::path::PathBuf;

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Window, div, px,
};
use rookery_tokens::space;
use rookery_ui::{MosaicEvent, Mosaic, ImageViewer, actions};

struct Album {
    mosaico: Entity<Mosaic>,
    visor: Entity<ImageViewer>,
    arquivos: Vec<PathBuf>,
    aberta: bool,
}

impl Album {
    fn novo(
        mosaico: Entity<Mosaic>,
        arquivos: Vec<PathBuf>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe_in(&mosaico, janela, |album, _, evento, janela, cx| {
            if let MosaicEvent::Opened(indice) = evento {
                album.abrir(*indice, janela, cx);
            }
        })
        .detach();
        Self {
            mosaico,
            visor: cx.new(ImageViewer::new),
            arquivos,
            aberta: false,
        }
    }

    fn abrir(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(foto) = self.mosaico.read(cx).photo(indice) else {
            return;
        };
        let Some(arquivo) = self.arquivos.get(indice).cloned() else {
            return;
        };
        let ler = move || Some(rookery_preview::open(&arquivo, 2048).ok()?.image);
        self.visor
            .update(cx, |visor, cx| visor.show(foto, ler, cx));
        self.visor.focus_handle(cx).focus(janela, cx);
        self.aberta = true;
        cx.notify();
    }

    fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.visor.update(cx, |visor, cx| visor.clear(cx));
        self.mosaico.focus_handle(cx).focus(janela, cx);
        self.aberta = false;
        cx.notify();
    }
}

impl Render for Album {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.aberta {
            return div().size_full().child(self.mosaico.clone());
        }
        div()
            .size_full()
            .p(px(space::S16))
            .on_action(cx.listener(|album, _: &actions::Close, janela, cx| album.fechar(janela, cx)))
            .child(self.visor.clone())
    }
}
```

- **Abrir:** `show` recebe a `Photo`, que aparece na hora, e uma função que abre a imagem. A `Photo` pode vir de `Mosaic::photo`, com a miniatura. A função roda fora da linha que desenha a tela, então pode ler o disco. O visor lê uma imagem por vez. Quem passa depressa por várias espera só a que já estava sendo lida, e as do meio são puladas. Não espere a rede dentro da função: enquanto ela não responde, nenhuma outra imagem abre.
- **Foto girada:** a câmera grava a foto deitada e anota a rotação no arquivo. O `rookery_preview::open` já entrega a imagem de pé. O `image::open` ignora a rotação.
- **Tamanho real:** é o da imagem que a função entregar. Uma cópia reduzida fica borrada de perto, e o visor não tem como avisar. O `rookery_preview::open` entrega JPEG, PNG, WebP e GIF inteiros. HEIC, TIFF, PSD, AVIF e BMP passam pelo macOS e só saem reduzidos: com 2048 de lado abrem, com 4096 devolvem `Failure::NoPreview`.
- **Memória:** a função roda de novo quando o zoom pede mais detalhe do que a tela inteira mostrava. Com a imagem inteira na tela, o visor guarda só uma cópia reduzida. De perto, guarda também a imagem aberta: 3 bytes por ponto, ou 4 se ela tiver transparência. Uma foto de 24 milhões de pontos ocupa 72 MB enquanto o zoom estiver ativo, e sai da memória dois segundos depois que ele deixa de precisar dela.
- **Tamanho:** a imagem é desenhada em blocos, e só os que aparecem vão para a placa de vídeo. Uma imagem maior que o limite da placa, de 16.384 pontos de lado, funciona igual.
- **Zoom:** `zoom` responde 1 no tamanho real, e `None` enquanto a imagem não abriu. Ele vai da imagem inteira até quatro vezes o tamanho real. A imagem menor que o espaço aparece ampliada até caber, mesmo que passe de quatro vezes, e o menor zoom dela é o tamanho real. `set_zoom` muda pelo centro, `fit` volta ao começo, e `ImageViewer::zoom_slider` monta o `Slider` já ligado ao visor. Para o deslizante acompanhar a pinça, observe o visor, como no exemplo.
- **Mouse e trackpad:** a pinça e ⌘ com a rolagem aproximam no lugar do mouse. A rolagem e o arrasto movem. O clique duplo alterna entre a imagem inteira e o tamanho real.
- **Teclado:** `+` e `-` mudam o zoom, `0` vai ao tamanho real e `9` mostra a imagem inteira, com ou sem ⌘. As setas movem a imagem, e com shift movem mais. Quando a imagem cabe na tela, o visor não usa as setas: elas chegam ao app, que pode passar para a próxima.
- **Prender a um ponto:** `attach` recebe a função que devolve o que fica por cima da imagem, cada peça com um `ImagePoint`. O ponto vai de 0 a 1 na largura e na altura, então vale para qualquer zoom e qualquer cópia da imagem. A peça fica com o meio nesse ponto, não muda de tamanho e é desenhada no mesmo quadro que a imagem. Dê a ela um nome para o leitor de tela. Quando o que está preso mudar, avise o visor com `cx.notify()`.
- **Achar o ponto:** `ViewerEvent::Clicked` traz o ponto do clique. O primeiro clique de um clique duplo também o envia, porque o visor não espera para saber se vem outro. Se o clique criar algo, peça a intenção antes, como o botão Anotar do exemplo. `on_image` recebe um lugar da janela e diz o ponto da imagem, ou `None` fora dela. `on_screen` faz o contrário.
- **Trocar e fechar:** outro `show` troca a imagem e volta à inteira. `clear` esvazia o visor e solta a memória. Se o arquivo mudar no disco, chame `show` de novo.
- **Margem:** dentro do painel da `WindowFrame`, deixe 16 em volta, como no exemplo. Encostado na borda, o visor deixa pontas nos cantos de baixo, porque o painel é mais redondo que ele.
- **Fundo:** os cantos são arredondados com a cor do painel. Se o visor ficar sobre outra cor, diga qual com `with_background(|theme| theme.background.inset)`.

# Rolagem e espera

`ScrollBar` fica por cima do conteúdo e some parada, salvo se o macOS pedir para mostrar sempre. `from_handle` acompanha uma `ScrollHandle` da GPUI. Para uma rolagem própria, `new` recebe a `ScrollMetrics`, e `on_scroll` diz para onde ir. Ponha a barra em um elemento com `relative`.

`PlaceholderCard` guarda o lugar do que ainda não chegou, na altura final. Ele só aparece depois de meio segundo, respira junto com os vizinhos e, depois de cinco segundos, mostra a frase de `describe`.

# Arquivos que chegam

```no_run
use gpui::{IntoElement, ParentElement};
use rookery_ui::{DropArea, Button, Icon, EmptyState};

fn vazio() -> impl IntoElement {
    DropArea::new("soltar", "Soltar arquivos")
        .on_drop(|caminhos, _, _| println!("{} arquivos", caminhos.len()))
        .child(
            EmptyState::new(Icon::Import, "Nada aqui ainda", "Solte um arquivo.")
                .action(Button::new("escolher", "Escolher pasta")),
        )
}
```

`ItemCard` mostra um item fora do mosaico, com nome, formato, selo e ações. Um clique escolhe, dois chamam `on_open`, e as ações aparecem com o mouse ou com o foco.

# Movimento

Cada peça já traz o movimento dela: o botão responde ao mouse em células, o interruptor desliza, o menu se abre a partir do botão e se desfaz de volta até ele. O app não liga nada. O comando roda na hora do clique, e o movimento vem depois.

`set_motion`, chamado depois de `init`, diz quem manda: `Motion::System`, que é o começo, segue o ajuste "Reduzir movimento" do macOS; `Full` e `Reduced` valem sempre. Reduzido, tudo troca de uma vez e nada se perde. Sem movimento em curso, nenhum quadro novo é pedido.

| Movimento | Como o app participa |
| :- | :- |
| Chegada | Ponha a foto em `PhotoReveal::new` com `LoadState::Loading` e troque para `LoadState::Ready` quando ela chegar. `order` faz os cartões abrirem em fila, e `radius` acompanha a moldura |
| Brilho | `IconButton::sparkle`, na estrela de favorito |
| Alerta | `show_error`, no `TextField` e no `Select` |
| Ninho | `DropArea::accept` recusa o arquivo que o app não abre: a borda não muda e o cursor avisa |
| Desdobrar | `FloatingSurface::unfold`, em uma superfície do app. As outras já se abrem sozinhas |
| Asa e Ramo | `WindowFrame::sidebar_column`, `WindowFrame::inspector_column` e `Branch` |
| Desfiar | `Mosaic::remove`. Para etiquetas, linhas e blocos, ponha cada um em uma `AnimatedList` com `child`: quem sai da lista se desfaz, e os vizinhos fecham o espaço. `gap` é a distância entre eles |
| Formação e Farejar | `Mosaic::set_view`, `Mosaic::rearrange` e `Mosaic::highlight_matches` |
| Mergulho | `Preview::open` com uma `Photo`. `with_image` ou `set_image` põe a foto inteira no lugar da miniatura, `is_open` diz se ela está na tela, e `PreviewClosed` avisa quando a pessoa fecha |
| Migração | `fly_to` leva as células da foto até o `NavItem` com o mesmo identificador. A contagem dele só muda quando elas pousam |
| Anoitecer | `set_color_mode`, com a tela dentro de um `Stage` |
| Revoada | `set_brand`, que troca as cores e o glifo da `Plate` |

## O palco

`Stage` é a raiz da janela. Ele desenha o tema antigo e o novo ao mesmo tempo enquanto a frente passa, e as células que voam por cima de tudo. Sem ele, o tema troca de uma vez e a pasta só acende. Com um leitor de tela ligado, o tema também troca de uma vez. Todo fundo do app que acompanha o tema usa `Backdrop`, e não uma cor fixa.

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_tokens::{ColorMode, radius};
use rookery_ui::{
    Backdrop, ThemeExt, PreviewClosed, Mosaic, Stage, Preview, fly_to, set_color_mode,
};

struct Tela {
    mosaico: Entity<Mosaic>,
    previa: Entity<Preview>,
}

impl Tela {
    fn nova(mosaico: Entity<Mosaic>, cx: &mut Context<Self>) -> Self {
        let previa = cx.new(Preview::new);
        cx.subscribe(&previa, |_, _, _: &PreviewClosed, _| println!("fechou")).detach();
        Self { mosaico, previa }
    }

    fn abrir(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(foto) = self.mosaico.read(cx).photo(indice) {
            self.previa.update(cx, |previa, cx| previa.open(foto, janela, cx));
        }
    }

    fn mover(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(foto) = self.mosaico.read(cx).photo(indice) {
            fly_to(foto.origin(), "viagens", [foto.color(); 3], janela, cx);
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(Backdrop::new(|tema| tema.background.panel).radius(radius::PANEL))
            .child(self.mosaico.clone())
            .child(self.previa.clone())
    }
}

fn raiz(tela: Entity<Tela>, janela: &mut Window, cx: &mut Context<Stage>) -> Stage {
    if cx.theme().mode == ColorMode::Light {
        set_color_mode(cx, ColorMode::Dark);
    }
    Stage::new(tela, janela, cx)
}
```

## Peças que são só movimento

| Peça | O que faz |
| :- | :- |
| `Weave` | Um bloco novo nasce de fios que se cruzam. Embrulhe só o bloco novo: ele anima quando aparece na tela |
| `Connector` | Uma linha liga dois pontos do elemento em volta. `on_touch` avisa quando ela chega, e `color` muda a cor |
| `Arc` | Quatro faixas de cor sobem pela base da janela. Só no claro |
| `Reveal` | O desenho da marca aparece aos poucos, a partir do `Side` dito em `head`, com uma frase embaixo |
| `Murmuration` | Um bando voa enquanto a imagem não fica pronta. Um por vez na tela |
| `Brood` | Os filhos saem do lugar do primeiro e pousam em colunas |
| `SoundBars` | Barras que seguem o volume do som. Com `Playback::Paused`, a onda fica fixa, e `time` escreve o tempo ao lado |
| `TypingDots` | Três peças pulam enquanto uma resposta não começa |

```no_run
use gpui::{IntoElement, ParentElement, Styled, div, point, px};
use rookery_tokens::neutral;
use rookery_ui::{LoadState, SoundBars, Fold, Axis, AnimatedList, Connector, Murmuration, Branch, Playback, Weave, TypingDots};

fn exemplos(volumes: Vec<f32>) -> impl IntoElement {
    let etiquetas = ["azul", "aves"].into_iter().fold(
        AnimatedList::new("etiquetas", Axis::Horizontal),
        |fila, nome| fila.child(nome, neutral::N100, div().child(nome)),
    );
    div()
        .relative()
        .child(etiquetas)
        .child(Branch::new("pastas", Fold::Open).child(div().child("Pantanal")))
        .child(Weave::new("bloco", div().child("Escreva aqui")))
        .child(
            Connector::new("ligacao", point(px(0.0), px(0.0)), point(px(200.0), px(80.0)))
                .on_touch(|_, _| println!("ligadas")),
        )
        .child(Murmuration::new("imagem", LoadState::Loading, "Passo 9 de 12", div()))
        .child(SoundBars::new("som", "Canto da gralha", Playback::Playing, volumes).time("0:42"))
        .child(TypingDots::new("resposta", "Pensando", [neutral::N300, neutral::N450, neutral::N700]))
}
```
