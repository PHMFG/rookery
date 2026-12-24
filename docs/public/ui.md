As peças da interface e o mosaico. Este pacote não lê banco nem disco: quem entrega os dados é o app.

# Começar

`iniciar` guarda as fontes, os atalhos e as cores do app. Chame uma vez, antes de abrir a janela. As cores vêm da `Brand`, e as peças nunca escrevem uma cor na tela.

```no_run
use gpui::App;
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{Glifo, iniciar, trocar_glifo, trocar_modo};

fn abrir(cx: &mut App) {
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    trocar_glifo(
        cx,
        Glifo::novo([0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
    );
    trocar_modo(cx, ColorMode::Dark);
}
```

# Claro e escuro

`iniciar` recebe um modo fixo. Para seguir o macOS, escolha `Aspecto::DoSistema` antes de abrir a janela e chame `acompanhar_sistema` em cada janela que o app abrir:

```no_run
use gpui::{App, AppContext, Context, IntoElement, Render, Window, WindowOptions};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{
    Aspecto, Palco, Segmentado, acompanhar_sistema, iniciar, trocar_aspecto,
};

const ASPECTOS: [(&str, Aspecto); 3] = [
    ("Automático", Aspecto::DoSistema),
    ("Claro", Aspecto::Claro),
    ("Escuro", Aspecto::Escuro),
];

struct Tela {
    aspecto: usize,
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let escolher = cx.processor(|tela: &mut Self, escolhido: usize, _, cx| {
            tela.aspecto = escolhido;
            trocar_aspecto(cx, ASPECTOS[escolhido].1);
            cx.notify();
        });
        ASPECTOS
            .into_iter()
            .fold(Segmentado::novo("tema", "Tema", self.aspecto), |tema, (nome, _)| {
                tema.opcao(nome)
            })
            .ao_escolher(escolher)
    }
}

fn abrir(aspecto: usize, cx: &mut App) {
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    trocar_aspecto(cx, ASPECTOS[aspecto].1);
    cx.open_window(WindowOptions::default(), move |janela, cx| {
        acompanhar_sistema(janela, cx);
        let tela = cx.new(|_| Tela { aspecto });
        cx.new(|cx| Palco::novo(tela, janela, cx))
    })
    .detach();
}
```

- **Sem piscar:** `trocar_aspecto` antes de `open_window` faz a janela já nascer no modo certo.
- **Na hora:** quando o macOS troca, o app troca também, sem reiniciar. Se ele estiver na frente e a tela estiver em um `Palco`, a troca é o Anoitecer. Atrás de outro app, a cor muda de uma vez.
- **Escolha da pessoa:** `Aspecto::Claro` e `Aspecto::Escuro` valem até a próxima escolha, mesmo que o macOS troque. Depois do primeiro `trocar_aspecto`, `trocar_modo` faz o mesmo com um `ColorMode`. O Rookery não guarda a escolha: grave no app e passe de novo ao abrir.
- **Sem `acompanhar_sistema`:** o app abre no modo do macOS e não muda mais. Em um modo fixo, a chamada não faz nada, então pode ficar sempre.
- **O que é do macOS:** depois de `trocar_aspecto`, a borda da janela e os painéis de abrir e guardar seguem o modo do app.
- **App que já seguia o macOS por conta própria:** com `observe_window_appearance` e `trocar_modo`, ele continua funcionando. Para passar para o `Aspecto`, tire esse código e ponha as duas chamadas do exemplo. Não use os dois juntos: o `trocar_modo` do código antigo contaria como escolha da pessoa, e o app pararia no modo atual.

# Dois jeitos de usar

- **Peça simples:** você cria a cada desenho e passa o estado. O app guarda o valor e troca quando a peça avisa. São `Botao`, `BotaoDeIcone`, `Interruptor`, `LinhaDeAjuste`, `MarcaDeSelecao`, `Segmentado`, `Abas`, `Deslizante`, `Medidor`, `AmostraDeCor`, `Paleta`, `Etiqueta`, `ItemDeNavegacao`, `Propriedade`, `Trilha`, `Progresso`, `BarraDeRolagem`, `CartaoEmEspera`, `CartaoDeItem`, `AreaDeSoltar`, `Vazio`, `Moldura`, `Placa`, `Chao`, `Ramo`, `Fila`, `Texto`, `Divisor`, `TituloDeGrupo` e `SuperficieFlutuante`.
- **Peça que lembra:** você cria uma vez com `cx.new` e guarda a `Entity`. Ela avisa por evento. São `Campo`, `CampoComSugestoes`, `AreaDeTexto`, `CampoNumerico`, `Busca`, `Seletor`, `Menu`, `Dialogo`, `Avisos`, `Previa`, `Visor`, `Palco` e `Mosaico`.

O aviso de uma peça chega fora da tela. Para mudar a tela dentro dele, use um destes, conforme o que o aviso entrega:

| O aviso recebe | Exemplo | Use |
| :- | :- | :- |
| Uma referência, a janela e o contexto | `ao_clicar`, `ao_soltar`, `ao_receber` | `cx.listener(\|tela, evento, janela, cx\| ...)` |
| Um valor, a janela e o contexto | `ao_trocar`, `ao_mudar` | `cx.processor(\|tela, valor, janela, cx\| ...)` |
| Só a janela e o contexto | `oferecer`, `ao_recolher`, `ao_remover` | `cx.weak_entity()` antes, e `tela.update(cx, ...)` dentro |

Toda peça que responde a uma ação tem papel e nome para o leitor de tela, entra na ordem do Tab e mostra o anel quando o foco chega pelo teclado. Uma peça desativada pede o motivo, que aparece na dica.

`tema`, da característica `ComTema`, entrega as cores do modo atual em qualquer `App` ou `Context`, e `tinta` converte uma `Color` para a tela. São para o app desenhar algo dele sem escrever cor.

# Botões e escolhas

```no_run
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Botao, BotaoDeIcone, Chave, Destaque, Estado, Icone, LinhaDeAjuste, Segmentado,
};

struct Ajustes {
    som: Chave,
    vista: usize,
    favorito: Estado,
}

impl Render for Ajustes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Botao::novo("importar", "Importar")
                    .destaque(Destaque::Primario)
                    .icone(Icone::Importar)
                    .ao_clicar(|_, _, _| {}),
            )
            .child(Botao::novo("exportar", "Exportar").desativado("Escolha um item antes"))
            .child(
                BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito")
                    .atalho("⌘D")
                    .estado(self.favorito),
            )
            .child(
                LinhaDeAjuste::nova("som", "Som ao importar", self.som)
                    .ajuda("Toca quando termina.")
                    .ao_trocar(cx.processor(|ajustes, nova, _, cx| {
                        ajustes.som = nova;
                        cx.notify();
                    })),
            )
            .child(
                Segmentado::novo("vista", "Vista", self.vista)
                    .opcao_com_icone(Icone::Mosaico, "Mosaico")
                    .opcao_com_icone(Icone::Lista, "Lista")
                    .ao_escolher(cx.processor(|ajustes, nova, _, cx| {
                        ajustes.vista = nova;
                        cx.notify();
                    })),
            )
    }
}
```

`Segmentado` recebe cada `opcao`, e `Abas`, cada `aba`. Os dois são uma parada só do Tab, e as setas trocam a escolha. `Interruptor` é a chave sozinha, e `MarcaDeSelecao` é a caixa com três estados: vazia, parcial e marcada, que avisa por `ao_marcar`. `Chave::outra` e `Marcacao::seguinte` dizem o valor depois do clique.

| Para mudar | Função |
| :- | :- |
| O botão grande ou comum | `Botao::tamanho` |
| O ícone preenchido, para um estado ligado | `Icone::cheio` |
| A explicação ao parar o mouse em algo do app | `Dica::ao_passar` |
| Uma etiqueta que a pessoa tira | `Etiqueta::ao_remover` |
| O caminho até a pasta atual | `Trilha::anterior`, uma vez para cada pasta |

`Deslizante` segue a mão, sem animação. `passo` diz de quanto em quanto ele anda, `dizer` escreve o valor para a dica e para o leitor de tela, e `ao_mudar` avisa durante o arraste. As setas andam um passo, com shift dez, e Home e End vão às pontas. `Medidor` tem cinco células e serve para a nota e para a semelhança: com `ao_mudar`, clique, setas e números mudam o valor; sem ele, só mostra.

```no_run
use gpui::{IntoElement, ParentElement, div};
use rookery_tokens::Color;
use rookery_ui::{AmostraDeCor, Deslizante, Medidor, Paleta};

fn detalhes(colunas: f32, nota: u8) -> impl IntoElement {
    div()
        .child(
            Deslizante::novo("colunas", "Tamanho das miniaturas", colunas, 120.0..=320.0)
                .passo(10.0)
                .dizer(|pontos| format!("{pontos:.0} pontos"))
                .ao_mudar(|novo, _, _| println!("{novo}")),
        )
        .child(Medidor::novo("nota", "Nota", nota).ao_mudar(|nova, _, _| println!("{nova}")))
        .child(Paleta::nova("paleta", [Color::hex(0x3A5F8A), Color::hex(0xE8D5B0)]))
        .child(AmostraDeCor::nova("fundo", Color::hex(0x3A5F8A)))
}
```

Clicar em uma cor da `Paleta` ou na `AmostraDeCor` copia o código dela.

# Texto

`Campo` cuida de cursor, seleção com mouse e teclado, acentos por composição, copiar, recortar, colar, desfazer e refazer. Texto colado com várias linhas vira uma linha só. O nome do `Campo` é para o leitor de tela e não aparece: escreva o rótulo ao lado, ou use `exemplo`. `trocar_texto` não avisa com `Mudou`. O erro de `mostrar_erro` fica até o app passar `None`.

```no_run
use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{Busca, Campo, CampoNumerico, EventoDoCampo, ModoDeBusca, Procurou, Seletor};

struct Formulario {
    nome: Entity<Campo>,
    colunas: Entity<CampoNumerico>,
    busca: Entity<Busca>,
    ordem: Entity<Seletor>,
}

impl Formulario {
    fn novo(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let nome = cx.new(|cx| Campo::novo("Nome", cx).exemplo("Nome da pasta", cx));
        cx.subscribe(&nome, |_, nome, evento, cx| {
            if matches!(evento, EventoDoCampo::Confirmou) && nome.read(cx).texto(cx).is_empty() {
                nome.update(cx, |nome, cx| {
                    nome.mostrar_erro(Some("Escreva um nome.".into()), cx);
                });
            }
        })
        .detach();
        let busca = cx.new(|cx| Busca::nova("Buscar na biblioteca", cx));
        cx.subscribe(&busca, |_, _, procurou: &Procurou, _| match procurou.modo {
            ModoDeBusca::Texto => println!("palavras: {}", procurou.texto),
            ModoDeBusca::Inteligente => println!("sentido: {}", procurou.texto),
        })
        .detach();
        Self {
            nome,
            colunas: cx.new(|cx| CampoNumerico::novo("Colunas", 4, 1..=9, janela, cx)),
            busca,
            ordem: cx.new(|cx| Seletor::novo("Ordem", ["Nome", "Data"], cx)),
        }
    }
}
```

`CampoNumerico` avisa com `TrocouNumero`, e `Seletor` avisa com `Escolheu`.

| Para mudar ou ler | Função |
| :- | :- |
| O texto do campo | `Campo::com_texto` ao criar, `trocar_texto` depois |
| Tudo escolhido, pronto para escrever por cima | `escolher_tudo` |
| O número | `numero`, `trocar_numero` |
| A opção do seletor | `escolhida` |
| Desligar e dizer o motivo | `desativar`, `ativar` |

`AreaDeTexto` é o campo de várias linhas, com as mesmas funções do `Campo`. Enter quebra a linha, ⌘Enter confirma, e as setas sobem e descem pela tela. Ela cresce com o texto entre o mínimo e o máximo de `linhas`; depois disso, rola.

`CampoComSugestoes` é o `Campo` com uma lista embaixo. A pessoa escreve sem perder o cursor, e pode escolher o que já existe ou confirmar um texto novo. Use quando há opções demais para um `Seletor`, como cidades ou assuntos.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Window};
use rookery_ui::{CampoComSugestoes, EventoDasSugestoes, Pedido, Sugestao};

struct Cidade {
    chave: u32,
    nome: String,
    visitas: u64,
}

struct Roteiro {
    destino: Entity<CampoComSugestoes<u32>>,
    cidades: Arc<[Cidade]>,
}

impl Roteiro {
    fn novo(cidades: Arc<[Cidade]>, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let destino = cx.new(|cx| CampoComSugestoes::novo("Destino", janela, cx));
        cx.subscribe(&destino, |roteiro, _, evento, cx| match evento {
            EventoDasSugestoes::Mudou(pedido) => roteiro.procurar(pedido.clone(), cx),
            EventoDasSugestoes::Escolheu(chave) => println!("cidade {chave}"),
            EventoDasSugestoes::Confirmou(nome) => println!("cidade nova: {nome}"),
        })
        .detach();
        Self { destino, cidades }
    }

    fn procurar(&mut self, pedido: Pedido, cx: &mut Context<Self>) {
        let (cidades, procurado) = (self.cidades.clone(), pedido.clone());
        let busca = cx.background_spawn(async move { parecidas(&cidades, procurado.texto()) });
        cx.spawn(async move |roteiro, cx| {
            let achadas = busca.await;
            roteiro.update(cx, |roteiro, cx| {
                roteiro
                    .destino
                    .update(cx, |destino, cx| destino.sugerir(&pedido, achadas, cx));
            })
        })
        .detach();
    }
}

fn parecidas(cidades: &[Cidade], texto: &str) -> Vec<Sugestao<u32>> {
    let texto = texto.trim().to_lowercase();
    cidades
        .iter()
        .filter(|cidade| !texto.is_empty() && cidade.nome.to_lowercase().starts_with(&texto))
        .map(|cidade| Sugestao::nova(cidade.chave, cidade.nome.clone()).numero(cidade.visitas))
        .collect()
}
```

- **Responda a todo `Mudou`,** mesmo sem nada achado. Até a resposta chegar, a lista mostra as opções de antes. Uma lista vazia fecha.
- **Resposta atrasada:** devolva as opções com o `Pedido` que chegou. A peça recusa sozinha a resposta de um texto antigo, e a que chega depois de Esc.
- **Ordem:** a lista mostra as opções na ordem em que você entrega, oito por vez.
- **Chave:** é o seu identificador da opção, e volta em `Escolheu`. Se a lista mudar enquanto a pessoa escolhe, o destaque e o clique continuam na mesma opção.
- **Depois de escolher,** o nome da opção fica no campo. Para juntar várias, chame `trocar_texto("")` ao receber `Escolheu` e mostre as escolhidas em uma `Fila` de `Etiqueta`.
- **Teclado:** ↑ e ↓ andam na lista, Enter escolhe, Esc fecha só a lista. Sem opção em destaque, Enter confirma o texto escrito.

`Texto` é o texto que não se edita. `cortado` tira o fim quando não cabe, `cortado_no_meio` guarda o fim do nome, `mudo` tira o texto do leitor de tela, para um rótulo que a peça ao lado já diz, `cor` troca a cor, como em `cor(cx.tema().text.weak)`, e `id` serve quando dois textos iguais ficam lado a lado.

A `Busca` de texto avisa a cada letra. A inteligente espera a pessoa parar de escrever. O botão que troca entre as duas aparece sempre: sem o modelo instalado, trate os dois modos como texto.

O atalho ⌘F só funciona se a tela responder à ação `acoes::Procurar` com `Busca::chamar`. Um atalho chega a quem tem o foco. Para ele valer logo ao abrir, crie um `cx.focus_handle()`, ponha na raiz da tela com `track_focus` e dê o foco a ele ao abrir a janela, como no guia `exemplo.md`.

# O que flutua

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Window, div};
use rookery_ui::{
    Aviso, Avisos, Botao, BotaoDeIcone, ComMenu, Dialogo, Entrada, Icone, ItemDeMenu, Menu,
    Natureza, Resposta,
};

struct Barra {
    menu: Entity<Menu>,
    apagar: Entity<Dialogo>,
    avisos: Entity<Avisos>,
}

impl Barra {
    fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let apagar = cx.new(|cx| {
            Dialogo::novo("Apagar 3 itens?", "Não dá para desfazer.", "Apagar", cx)
                .natureza(Natureza::Apagar)
        });
        cx.subscribe_in(&apagar, janela, |barra, _, resposta, janela, cx| {
            if matches!(resposta, Resposta::Confirmou) {
                let aviso = Aviso::novo("3 itens apagados.").oferecer("Desfazer", |_, _| {});
                barra
                    .avisos
                    .update(cx, |avisos, cx| avisos.mostrar(aviso, janela, cx));
            }
        })
        .detach();
        let pedir = apagar.clone();
        let entradas: [Entrada; 3] = [
            ItemDeMenu::novo("Mover para")
                .submenu([ItemDeMenu::novo("Viagens").ao_escolher(|_, _| {}).into()])
                .into(),
            Entrada::Divisor,
            ItemDeMenu::novo("Apagar")
                .icone(Icone::Lixeira)
                .natureza(Natureza::Apagar)
                .ao_escolher(move |janela, cx| {
                    pedir.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
                })
                .into(),
        ];
        Self {
            menu: cx.new(|cx| Menu::novo("Ações do item", entradas, cx)),
            apagar,
            avisos: cx.new(Avisos::novos),
        }
    }
}

impl Render for Barra {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let gatilho = BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações")
            .ao_clicar(Menu::alternador(&self.menu));
        div()
            .child(ComMenu::novo(gatilho, &self.menu))
            .child(self.apagar.clone())
            .child(self.avisos.clone())
    }
}
```

- **Menu:** `marcado` põe o sinal de escolhido, e `trocar_entradas` muda a lista. Setas andam, Enter escolhe, a primeira letra leva ao item, Esc fecha um nível de cada vez. `Menu::abrir_em` abre em um ponto, para o botão direito. Ao fechar, `aberto` já responde `false`, o foco volta e a ação roda na hora; só a imagem demora um terço de segundo para se desfazer, sem receber clique nem tecla. Por isso, deixe a `Entity<Menu>` sempre na tela, e não só enquanto `aberto` for verdadeiro.
- **Diálogo:** prende o foco enquanto está aberto e devolve ao fechar. Com `Natureza::Apagar`, começa no Cancelar, e Enter em um campo não confirma. `Dialogo::conteudo` recebe um campo.
- **Pergunta que muda:** o texto do `Dialogo` não troca depois de criado. Para "Apagar 3 itens?" com o número certo, crie o diálogo na hora de perguntar.
- **Desfazer no aviso:** chame a função contrária com os mesmos itens, como mostra o guia `exemplo.md`. Voltar "a última mudança" pode voltar outra, feita depois.
- **Aviso:** o comum some em 5 segundos, e o que oferece uma ação, em 10. O tempo para com o mouse em cima ou o foco dentro. `Aviso::andamento` fica até o app trocar ou fechar. O leitor de tela diz cada aviso uma vez, com o nome da ação oferecida. Do andamento, ele diz só o primeiro passo. `Aviso::erro` interrompe a fala que estiver no meio.

# Teclas prontas

`iniciar` liga estas teclas. Cada uma chega como uma ação do módulo `acoes` a quem tem o foco e, se ninguém responder, sobe até a raiz da tela. Para tratar uma no app, use `on_action` em um elemento que tenha o foco dentro dele.

| Ação | Tecla | Quem já responde |
| :- | :- | :- |
| `Fechar` | Esc | `Menu`, `Dialogo`, `Previa`, `Seletor`, `Busca`, a `Moldura` com algo por cima, o `CampoComSugestoes` com a lista aberta, e o `Mosaico` com itens escolhidos |
| `Procurar` | ⌘F | Ninguém: o app chama `Busca::chamar` |
| `Avancar`, `Voltar` | Tab, shift Tab | O Rookery, que leva o foco à peça seguinte ou à anterior |
| `Confirmar` | Enter no `Campo`, ⌘Enter na `AreaDeTexto` | O campo, que avisa com `EventoDoCampo::Confirmou`, e o `Dialogo` em volta dele. No `CampoComSugestoes`, o aviso é `EventoDasSugestoes::Confirmou`; com uma opção em destaque, o Enter só escolhe a opção, e o `Dialogo` não confirma |
| `EscolherTudo` | ⌘A em um campo ou no mosaico | O campo ou o mosaico |
| `Copiar`, `Recortar`, `Colar` | ⌘C, ⌘X, ⌘V em um campo | O campo |
| `Desfazer`, `Refazer` | ⌘Z, shift ⌘Z em um campo | O campo |

Fora de um campo, as teclas das três últimas linhas ficam livres para o app ligar às ações dele, menos o ⌘A no mosaico.

# Moldura da janela

```no_run
use gpui::{IntoElement, div};
use rookery_ui::{
    BotaoDeIcone, Estado, Icone, ItemDeNavegacao, Moldura, Onde, Placa, PorCima, Propriedade,
};

fn janela(por_cima: PorCima) -> impl IntoElement {
    let placa = Placa::nova("exemplo")
        .acao(BotaoDeIcone::novo("novo", Icone::Mais, "Novo").onde(Onde::Placa));
    Moldura::nova(placa, div())
        .na_barra(
            ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo")
                .contagem("300")
                .estado(Estado::Ativo)
                .ao_receber(|itens, _, _| println!("{} itens", itens.0.quantos())),
        )
        .inspetor(Propriedade::nova("formato", "Formato", "PNG"))
        .por_cima(por_cima)
        .ao_recolher(|_, _| {})
}
```

`acao` põe os botões da placa embaixo, na linha do nome. `no_canto` põe um no canto de cima, na linha dos três botões da janela, que é o lugar de recolher a barra. Na janela compacta, a placa tem uma linha só, e o botão do canto fica no fim dela.

Quando a barra se recolhe, a placa vai junto, e o botão some com ela. Enquanto a placa não aparece, mostre o mesmo botão nas ferramentas. O que ele muda depende da largura: em janela estreita ou compacta, `por_cima`; nas outras, `coluna_lateral`.

```no_run
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    div,
};
use rookery_ui::{
    BotaoDeIcone, Coluna, Icone, ItemDeNavegacao, Moldura, Onde, Placa, PorCima, Quebra, acoes,
};

struct Tela {
    foco: FocusHandle,
    lateral: Coluna,
    por_cima: PorCima,
}

impl Tela {
    fn nova(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        foco.focus(janela, cx);
        cx.on_focus_lost(janela, |tela, janela, cx| tela.foco.focus(janela, cx))
            .detach();
        Self {
            foco,
            lateral: Coluna::Aberta,
            por_cima: PorCima::Nada,
        }
    }

    fn placa_a_vista(&self, quebra: Quebra) -> bool {
        match quebra {
            Quebra::Compacta => true,
            Quebra::Estreita => self.por_cima == PorCima::Barra,
            Quebra::Media | Quebra::Larga => self.lateral == Coluna::Aberta,
        }
    }

    fn recolher(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        match Quebra::da_largura(janela.viewport_size().width) {
            Quebra::Compacta | Quebra::Estreita => {
                self.por_cima = match self.por_cima {
                    PorCima::Barra => PorCima::Nada,
                    PorCima::Nada | PorCima::Inspetor => PorCima::Barra,
                };
            }
            Quebra::Media | Quebra::Larga => {
                self.lateral = match self.lateral {
                    Coluna::Aberta => Coluna::Recolhida,
                    Coluna::Recolhida => Coluna::Aberta,
                };
            }
        }
        cx.notify();
    }

    fn fechar(&mut self, cx: &mut Context<Self>) {
        self.por_cima = PorCima::Nada;
        cx.notify();
    }
}

impl Render for Tela {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        let botao = BotaoDeIcone::novo("barra", Icone::Barra, "Barra lateral")
            .ao_clicar(cx.listener(|tela, _, janela, cx| tela.recolher(janela, cx)));
        let placa = Placa::nova("exemplo");
        let moldura = if self.placa_a_vista(quebra) {
            Moldura::nova(placa.no_canto(botao.onde(Onde::Placa)), div())
        } else {
            Moldura::nova(placa, div()).ferramenta(botao)
        };
        let tela = cx.weak_entity();
        let moldura = moldura
            .na_barra(ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo"))
            .coluna_lateral(self.lateral)
            .por_cima(self.por_cima)
            .ao_recolher(move |_, cx| {
                let _a_tela_fechou = tela.update(cx, |tela, cx| tela.fechar(cx));
            });
        div()
            .size_full()
            .track_focus(&self.foco)
            .on_action(cx.listener(|tela, _: &acoes::Fechar, _, cx| tela.fechar(cx)))
            .child(moldura)
    }
}
```

Hoje, quem abre a barra pelo teclado perde o foco, porque o botão muda de lugar, e o Esc não chega à `Moldura`. Por isso o exemplo faz duas coisas: devolve o foco à raiz com `on_focus_lost` e trata `acoes::Fechar` ali. Uma sem a outra não basta.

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

`coluna_lateral` e `coluna_do_inspetor` recebem uma `Coluna`, aberta ou recolhida, para um botão do app esconder a coluna em janela larga. A borda do painel desliza até o novo lugar. `Ramo` guarda as pastas de dentro: com a `Dobra` aberta, elas descem abaixo da pasta, e com ela fechada, somem.

`na_barra` e `ferramenta` somam: chame uma vez para cada peça. `inspetor` guarda só a última chamada: junte tudo em um `div`. `ferramenta` põe a busca e os botões no topo do painel, e `nivel` recua uma pasta dentro da outra. São dois recuos: a partir do terceiro nível, as pastas ficam alinhadas com as do segundo.

A moldura pinta o próprio fundo, e a janela é arrastada pela `Placa`. Ela se arruma pela largura da janela. Abaixo de 1120, o inspetor sai. Abaixo de 800, a barra também. Abaixo de 560, a placa vai para o topo. O que saiu volta por cima do painel com `por_cima`, que recebe `PorCima::Barra`, `PorCima::Inspetor` ou `PorCima::Nada`, e Esc ou um clique fora chama `ao_recolher`. `Quebra::da_largura` recebe a largura da janela e responde `Compacta`, `Estreita`, `Media` ou `Larga`.

# Mosaico

O mosaico pede as imagens por um `Acervo`. A leitura roda fora da linha que desenha a tela, e só ficam na memória as imagens da tela e as que estão por perto: meia tela do lado para onde a pessoa rola, e bem menos do outro. Com a rolagem parada, sobram as da tela e um terço de tela para cada lado.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, SharedString};
use rookery_tokens::Color;
use rookery_ui::{Acervo, EventoDoMosaico, Mosaico, Quadro};

struct Fotos;

impl Acervo for Fotos {
    fn total(&self) -> usize {
        300
    }

    fn quadro(&self, _indice: usize) -> Quadro {
        Quadro {
            largura: 4.0,
            altura: 3.0,
            cor: Color::hex(0x3A5F8A),
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }

    fn nome(&self, indice: usize) -> String {
        format!("Foto {}", indice + 1)
    }
}

struct Biblioteca {
    mosaico: Entity<Mosaico>,
}

impl Biblioteca {
    fn nova(cx: &mut Context<Self>) -> Self {
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Fotos), cx));
        cx.subscribe(&mosaico, |_, mosaico, evento, cx| match evento {
            EventoDoMosaico::MudouSelecao => {
                println!("{} escolhidos", mosaico.read(cx).selecao().quantos());
            }
            EventoDoMosaico::Abriu(indice) => println!("abrir {indice}"),
            EventoDoMosaico::PediuPrevia(indice) => println!("prévia de {indice}"),
            EventoDoMosaico::PediuMenu(_) => println!("menu do item"),
        })
        .detach();
        Self { mosaico }
    }
}
```

- **Escolher:** clique, ⌘ soma ou tira, shift estende, ⌘A pega tudo, Esc limpa. O botão direito escolhe a foto embaixo do mouse antes de avisar com `PediuMenu`, a não ser que ela já esteja entre as escolhidas: aí o menu vale para todas. Arrastar a partir de um vão desenha um retângulo que escolhe tudo o que toca, e passar da borda rola a tela. A `Selecao` guarda faixas, então escolher 100 mil itens não pesa.
- **Teclado:** o mosaico é uma parada só do Tab. Setas andam, Home e End vão às pontas, Enter abre, Espaço pede a prévia. Dois cliques também abrem.
- **Arrastar:** dentro do app, quem recebe trata `ItensArrastados`, como o `ItemDeNavegacao::ao_receber`. Para soltar em outro app, `Mosaico::arrastar_arquivos` diz os caminhos.
- **Vista:** `trocar_vista` recebe uma `Vista`. `Mosaico` guarda a proporção de cada foto, `Grade` põe todas em quadros iguais e `Lista` dá uma linha a cada item. Na grade, a foto não é deformada: o que passa do quadro é cortado, com o centro à mostra. A troca mantém a seleção e o ponto da rolagem, e voltar para a vista de antes volta ao mesmo lugar. Para lembrar a vista de cada pasta, guarde o que `vista` responde. `mostrar_legendas` recebe uma `Legenda`, `Visivel` ou `Oculta`, e põe o nome e o `Acervo::formato` embaixo de cada foto. A pinça e `trocar_coluna` mudam o tamanho das miniaturas, e `coluna` diz o atual.
- **Selo:** `Acervo::selo` escreve sobre a foto o que a pessoa precisa saber antes de abrir, como "3D" ou a duração de um vídeo. O leitor de tela lê o selo depois do nome. Na lista, ele não aparece.
- **Ações:** `com_acoes` põe botões no canto da foto, como mostra o exemplo abaixo.
- **Dados na lista:** `mostrar_colunas` recebe as colunas que o app escolheu, na ordem. `Acervo::dado` diz o texto de cada uma, pela posição da coluna. O exemplo está abaixo.
- **Trocar com movimento:** `rearrumar` recebe a lista nova e uma função que diz onde cada item estava; os cartões deslizam até o lugar. `excluir` recebe os excluídos e a lista sem eles: as fotos se desfazem e os vizinhos fecham o espaço. `farejar` serve à pesquisa inteligente: cobre de cinza o que não combina e só depois rearruma. Nas três, a lista nova vale na hora, e o clique acerta o item certo durante o movimento. `rearrumar` e `excluir` mantêm a rolagem, e `farejar` volta ao começo.
- **Esperar:** `esperar` mostra cartões vazios no lugar até a próxima `trocar_acervo`, e a frase aparece depois de cinco segundos.
- **Abrir:** `foto` entrega a `Foto` de um item que está na tela, com o lugar dela em `origem`, para a `Previa` e para `migrar`. Depois de trocar a lista, ela só volta a responder quando a tela redesenhar: para usar a `Foto` de um item que vai sair, peça antes.
- **Trocar o que aparece:** `trocar_acervo` recebe a lista em um `Arc`, a janela e o contexto, mostra a lista nova, limpa a seleção e mantém a rolagem. Ao mudar de pasta, chame também `rolar_ate(0.0)`. `rearrumar`, `excluir` e `farejar` também limpam a seleção, e as quatro avisam com `MudouSelecao`. Para começar antes de ter o que mostrar, crie o mosaico com um `Acervo` de total zero e chame `esperar`. Para guardar a escolha, monte a `Selecao` com as posições novas e passe por `trocar_selecao`.
- **Posição:** `revelar` traz um item para a tela. `rolagem`, `rolagem_maxima` e `rolar_ate` tratam a posição em pontos.
- **Colunas:** `trocar_coluna` muda a largura mínima, de 120 a 320.
- **Nome:** o leitor de tela lê `Acervo::nome`. Sem ele, lê a posição do item.

As ações de um item aparecem com o mouse sobre ele ou, pelo teclado, no item em foco. O mosaico chama a função de novo a cada desenho, então o botão mostra o estado do momento. Ela recebe a posição do item na lista, e a posição muda quando a lista muda. Por isso o exemplo guarda o número de cada foto e só usa a posição para achá-lo:

```no_run
use std::collections::HashSet;
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    Acervo, BotaoDeIcone, Estado, EventoDoMosaico, Icone, ItemDeMenu, Menu, Mosaico,
};

struct Album {
    menu: Entity<Menu>,
    mosaico: Entity<Mosaico>,
}

impl Album {
    fn novo(
        fotos: Arc<dyn Acervo>,
        numeros: Entity<Vec<u32>>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let favoritos = cx.new(|_| HashSet::new());
        let alvo = cx.new(|_| Vec::new());
        let apagadas = alvo.clone();
        let apagar = ItemDeMenu::novo("Apagar").ao_escolher(move |_, cx| {
            println!("apagar as fotos {:?}", apagadas.read(cx));
        });
        let menu = cx.new(|cx| Menu::novo("Ações do item", [apagar.into()], cx));
        let (marcados, opcoes) = (favoritos.clone(), menu.clone());
        let (na_lista, clicada) = (numeros.clone(), alvo.clone());
        let mosaico = cx.new(|cx| {
            Mosaico::novo(fotos, cx).com_acoes(move |indice, cx| {
                let Some(foto) = na_lista.read(cx).get(indice).copied() else {
                    return Vec::new();
                };
                let estado = if marcados.read(cx).contains(&foto) {
                    Estado::Ativo
                } else {
                    Estado::Comum
                };
                let (marcados, opcoes, clicada) = (marcados.clone(), opcoes.clone(), clicada.clone());
                vec![
                    BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito")
                        .estado(estado)
                        .ao_clicar(move |_, _, cx| {
                            marcados.update(cx, |marcados, cx| {
                                if !marcados.remove(&foto) {
                                    marcados.insert(foto);
                                }
                                cx.notify();
                            });
                        }),
                    BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações").ao_clicar(
                        move |clique, janela, cx| {
                            let ponto = clique.position();
                            clicada.update(cx, |alvo, _| *alvo = vec![foto]);
                            opcoes.update(cx, |menu, cx| menu.abrir_em(ponto, janela, cx));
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
            if let EventoDoMosaico::PediuMenu(ponto) = evento {
                let numeros = numeros.read(cx);
                let escolhidas = mosaico.read(cx).selecao().indices();
                let escolhidas = escolhidas.filter_map(|indice| numeros.get(indice).copied());
                let escolhidas = escolhidas.collect();
                alvo.update(cx, |alvo, _| *alvo = escolhidas);
                album
                    .menu
                    .update(cx, |menu, cx| menu.abrir_em(*ponto, janela, cx));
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
- Hoje nenhuma tecla abre o menu do botão direito. Para quem usa o teclado, deixe à vista um botão como "Mais ações": o Tab chega nele, e Enter abre o menu. Na lista, ponha esse botão nas ferramentas da `Moldura`.
- Quando a ação muda algo que o botão mostra, avise o mosaico com `cx.notify()`, para ele desenhar de novo.
- Cabem dois ou três botões. Se faltar largura, eles descem para baixo do selo.

Para a lista mostrar os dados dos itens em colunas:

```no_run
use std::sync::Arc;

use gpui::Context;
use rookery_tokens::Color;
use rookery_ui::{Acervo, ColunaDaLista, Mosaico, Quadro, Vista};

struct Fotos;

impl Acervo for Fotos {
    fn total(&self) -> usize {
        300
    }

    fn quadro(&self, _indice: usize) -> Quadro {
        Quadro {
            largura: 4.0,
            altura: 3.0,
            cor: Color::hex(0x3A5F8A),
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }

    fn dado(&self, _indice: usize, coluna: usize) -> String {
        match coluna {
            0 => "PNG".to_owned(),
            1 => "4032 × 3024".to_owned(),
            _ => String::new(),
        }
    }
}

fn lista(cx: &mut Context<Mosaico>) -> Mosaico {
    let mut mosaico = Mosaico::novo(Arc::new(Fotos), cx);
    mosaico.mostrar_colunas(
        [
            ColunaDaLista::nova("Formato", 56.0),
            ColunaDaLista::nova("Medidas", 88.0).numero(),
        ],
        cx,
    );
    mosaico.trocar_vista(Vista::Lista, cx);
    mosaico
}
```

- A coluna do nome vem sempre primeiro e fica com a largura que sobra. As outras têm a largura pedida, em pontos.
- `numero` encosta o texto na direita, para comparar tamanhos e medidas.
- Quando não cabem todas, as últimas saem primeiro. Ponha as mais importantes no começo.
- O leitor de tela lê o nome da coluna antes de cada dado. Um dado vazio não é lido. A coluna que não coube é lida.
- `dado` roda a cada desenho, uma vez por célula à vista. Com um leitor de tela ligado, roda também nas colunas que não couberam. Deixe o texto pronto antes, sem ler o disco ali.
- O tamanho do arquivo só vem na `ItemDetails`, um item de cada vez. Hoje não há leitura em lote, como a dos nomes. Para uma coluna de tamanho, leia as fichas fora da linha que desenha a tela e guarde os textos.
- Com colunas, o `Acervo::formato` não aparece sozinho. Sem elas, a lista mostra o nome e o formato.

`Selecao` nasce com `nenhuma`, `so` ou `da_faixa`, muda com `juntar` e `tirar`, e se lê com `quantos`, `contem` e `indices`.

`Disposicao::calcular` arruma os quadros em colunas sem abrir janela, e `na_faixa` diz o que aparece entre duas alturas. Servem para testar e para montar outra lista com o mesmo desenho.

# Imagem com zoom

A `Previa` mostra uma foto por cima da tela e fecha. O `Visor` fica dentro da tela, ocupa o espaço que o app der e serve para olhar de perto: mostra a imagem inteira e aproxima até cada ponto dela ocupar um ponto da tela, sem borrar.

```no_run
use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use rookery_ui::{Botao, EventoDoVisor, Foto, PontoDaImagem, Preso, Visor};

struct Aberta {
    visor: Entity<Visor>,
    anotando: bool,
}

impl Aberta {
    fn nova(foto: Foto, caminho: PathBuf, cx: &mut Context<Self>) -> Self {
        let notas = cx.new(|_| vec![(PontoDaImagem { x: 0.5, y: 0.25 }, "O bico é azul")]);
        let presas = notas.clone();
        let visor = cx.new(|cx| {
            let mut visor = Visor::novo(cx).prender(move |cx| {
                let notas = presas.read(cx).iter().enumerate();
                notas
                    .map(|(indice, (ponto, texto))| {
                        let texto = *texto;
                        let marca = Botao::novo(("nota", indice), format!("{}", indice + 1))
                            .ao_clicar(move |_, _, _| println!("{texto}"));
                        Preso::novo(*ponto, marca)
                    })
                    .collect()
            });
            let abrir = move || Some(rookery_preview::open(&caminho, 2048).ok()?.image);
            visor.mostrar(foto, abrir, cx);
            visor
        });
        cx.observe(&visor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&visor, move |aberta, visor, evento, cx| match evento {
            EventoDoVisor::Clicou(ponto) => {
                if std::mem::take(&mut aberta.anotando) {
                    notas.update(cx, |notas, _| notas.push((*ponto, "Nota nova")));
                    visor.update(cx, |_, cx| cx.notify());
                }
            }
            EventoDoVisor::NaoAbriu => println!("a imagem não abriu"),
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
        let anotar = Botao::novo("anotar", "Anotar")
            .ao_clicar(cx.listener(|aberta, _, _, _| aberta.anotando = true));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(anotar)
            .child(div().w(px(96.0)).child(Visor::deslizante(&self.visor, cx)))
            .child(div().flex_1().min_h_0().child(self.visor.clone()))
    }
}
```

Para abrir no `Visor` uma foto do mosaico, dê a ele a `Foto` do item e o foco, e devolva o foco ao fechar:

```no_run
use std::path::PathBuf;

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Window, div, px,
};
use rookery_tokens::space;
use rookery_ui::{EventoDoMosaico, Mosaico, Visor, acoes};

struct Album {
    mosaico: Entity<Mosaico>,
    visor: Entity<Visor>,
    arquivos: Vec<PathBuf>,
    aberta: bool,
}

impl Album {
    fn novo(
        mosaico: Entity<Mosaico>,
        arquivos: Vec<PathBuf>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe_in(&mosaico, janela, |album, _, evento, janela, cx| {
            if let EventoDoMosaico::Abriu(indice) = evento {
                album.abrir(*indice, janela, cx);
            }
        })
        .detach();
        Self {
            mosaico,
            visor: cx.new(Visor::novo),
            arquivos,
            aberta: false,
        }
    }

    fn abrir(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(foto) = self.mosaico.read(cx).foto(indice) else {
            return;
        };
        let Some(arquivo) = self.arquivos.get(indice).cloned() else {
            return;
        };
        let ler = move || Some(rookery_preview::open(&arquivo, 2048).ok()?.image);
        self.visor
            .update(cx, |visor, cx| visor.mostrar(foto, ler, cx));
        self.visor.focus_handle(cx).focus(janela, cx);
        self.aberta = true;
        cx.notify();
    }

    fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.visor.update(cx, |visor, cx| visor.tirar(cx));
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
            .on_action(cx.listener(|album, _: &acoes::Fechar, janela, cx| album.fechar(janela, cx)))
            .child(self.visor.clone())
    }
}
```

- **Abrir:** `mostrar` recebe a `Foto`, que aparece na hora, e uma função que abre a imagem. A `Foto` pode vir de `Mosaico::foto`, com a miniatura. A função roda fora da linha que desenha a tela, então pode ler o disco. O visor lê uma imagem por vez. Quem passa depressa por várias espera só a que já estava sendo lida, e as do meio são puladas. Não espere a rede dentro da função: enquanto ela não responde, nenhuma outra imagem abre.
- **Foto girada:** a câmera grava a foto deitada e anota a rotação no arquivo. O `rookery_preview::open` já entrega a imagem de pé. O `image::open` ignora a rotação.
- **Tamanho real:** é o da imagem que a função entregar. Uma cópia reduzida fica borrada de perto, e o visor não tem como avisar. O `rookery_preview::open` entrega JPEG, PNG, WebP e GIF inteiros. HEIC, TIFF, PSD, AVIF e BMP passam pelo macOS e só saem reduzidos: com 2048 de lado abrem, com 4096 devolvem `Failure::NoPreview`.
- **Memória:** a função roda de novo quando o zoom pede mais detalhe do que a tela inteira mostrava. Com a imagem inteira na tela, o visor guarda só uma cópia reduzida. De perto, guarda também a imagem aberta: 3 bytes por ponto, ou 4 se ela tiver transparência. Uma foto de 24 milhões de pontos ocupa 72 MB enquanto o zoom estiver ativo, e sai da memória dois segundos depois que ele deixa de precisar dela.
- **Tamanho:** a imagem é desenhada em blocos, e só os que aparecem vão para a placa de vídeo. Uma imagem maior que o limite da placa, de 16.384 pontos de lado, funciona igual.
- **Zoom:** `zoom` responde 1 no tamanho real, e `None` enquanto a imagem não abriu. Ele vai da imagem inteira até quatro vezes o tamanho real. A imagem menor que o espaço aparece ampliada até caber, mesmo que passe de quatro vezes, e o menor zoom dela é o tamanho real. `trocar_zoom` muda pelo centro, `mostrar_inteira` volta ao começo, e `Visor::deslizante` monta o `Deslizante` já ligado ao visor. Para o deslizante acompanhar a pinça, observe o visor, como no exemplo.
- **Mouse e trackpad:** a pinça e ⌘ com a rolagem aproximam no lugar do mouse. A rolagem e o arrasto movem. O clique duplo alterna entre a imagem inteira e o tamanho real.
- **Teclado:** `+` e `-` mudam o zoom, `0` vai ao tamanho real e `9` mostra a imagem inteira, com ou sem ⌘. As setas movem a imagem, e com shift movem mais. Quando a imagem cabe na tela, o visor não usa as setas: elas chegam ao app, que pode passar para a próxima.
- **Prender a um ponto:** `prender` recebe a função que devolve o que fica por cima da imagem, cada peça com um `PontoDaImagem`. O ponto vai de 0 a 1 na largura e na altura, então vale para qualquer zoom e qualquer cópia da imagem. A peça fica com o meio nesse ponto, não muda de tamanho e é desenhada no mesmo quadro que a imagem. Dê a ela um nome para o leitor de tela. Quando o que está preso mudar, avise o visor com `cx.notify()`.
- **Achar o ponto:** `EventoDoVisor::Clicou` traz o ponto do clique. O primeiro clique de um clique duplo também o envia, porque o visor não espera para saber se vem outro. Se o clique criar algo, peça a intenção antes, como o botão Anotar do exemplo. `na_imagem` recebe um lugar da janela e diz o ponto da imagem, ou `None` fora dela. `na_tela` faz o contrário.
- **Trocar e fechar:** outro `mostrar` troca a imagem e volta à inteira. `tirar` esvazia o visor e solta a memória. Se o arquivo mudar no disco, chame `mostrar` de novo.
- **Margem:** dentro do painel da `Moldura`, deixe 16 em volta, como no exemplo. Encostado na borda, o visor deixa pontas nos cantos de baixo, porque o painel é mais redondo que ele.
- **Fundo:** os cantos são arredondados com a cor do painel. Se o visor ficar sobre outra cor, diga qual com `com_fundo(|tema| tema.background.inset)`.

# Rolagem e espera

`BarraDeRolagem` fica por cima do conteúdo e some parada, salvo se o macOS pedir para mostrar sempre. `da_alca` acompanha uma `ScrollHandle` da GPUI. Para uma rolagem própria, `nova` recebe a `Rolagem`, e `ao_rolar` diz para onde ir. Ponha a barra em um elemento com `relative`.

`CartaoEmEspera` guarda o lugar do que ainda não chegou, na altura final. Ele só aparece depois de meio segundo, respira junto com os vizinhos e, depois de cinco segundos, mostra a frase de `dizer`.

# Arquivos que chegam

```no_run
use gpui::{IntoElement, ParentElement};
use rookery_ui::{AreaDeSoltar, Botao, Icone, Vazio};

fn vazio() -> impl IntoElement {
    AreaDeSoltar::nova("soltar", "Soltar arquivos")
        .ao_soltar(|caminhos, _, _| println!("{} arquivos", caminhos.len()))
        .child(
            Vazio::novo(Icone::Importar, "Nada aqui ainda", "Solte um arquivo.")
                .acao(Botao::novo("escolher", "Escolher pasta")),
        )
}
```

`CartaoDeItem` mostra um item fora do mosaico, com nome, formato, selo e ações. Um clique escolhe, dois chamam `ao_abrir`, e as ações aparecem com o mouse ou com o foco.

# Movimento

Cada peça já traz o movimento dela: o botão responde ao mouse em células, o interruptor desliza, o menu se abre a partir do botão e se desfaz de volta até ele. O app não liga nada. O comando roda na hora do clique, e o movimento vem depois.

`trocar_movimento`, chamado depois de `iniciar`, diz quem manda: `Movimento::DoSistema`, que é o começo, segue o ajuste "Reduzir movimento" do macOS; `Completo` e `Reduzido` valem sempre. Reduzido, tudo troca de uma vez e nada se perde. Sem movimento em curso, nenhum quadro novo é pedido.

| Movimento | Como o app participa |
| :- | :- |
| Chegada | Ponha a foto em `Chegada::nova` com `Carga::Esperando` e troque para `Carga::Pronta` quando ela chegar. `ordem` faz os cartões abrirem em fila, e `raio` acompanha a moldura |
| Brilho | `BotaoDeIcone::brilhar`, na estrela de favorito |
| Alerta | `mostrar_erro`, no `Campo` e no `Seletor` |
| Ninho | `AreaDeSoltar::aceitar` recusa o arquivo que o app não abre: a borda não muda e o cursor avisa |
| Desdobrar | `SuperficieFlutuante::desdobrar`, em uma superfície do app. As outras já se abrem sozinhas |
| Asa e Ramo | `Moldura::coluna_lateral`, `Moldura::coluna_do_inspetor` e `Ramo` |
| Desfiar | `Mosaico::excluir`. Para etiquetas, linhas e blocos, ponha cada um em uma `Fila` com `peca`: quem sai da lista se desfaz, e os vizinhos fecham o espaço. `vao` é a distância entre eles |
| Formação e Farejar | `Mosaico::trocar_vista`, `Mosaico::rearrumar` e `Mosaico::farejar` |
| Mergulho | `Previa::abrir` com uma `Foto`. `com_imagem` ou `trocar_imagem` põe a foto inteira no lugar da miniatura, `aberta` diz se ela está na tela, e `FechouPrevia` avisa quando a pessoa fecha |
| Migração | `migrar` leva as células da foto até o `ItemDeNavegacao` com o mesmo identificador. A contagem dele só muda quando elas pousam |
| Anoitecer | `trocar_modo`, com a tela dentro de um `Palco` |
| Revoada | `trocar_marca`, que troca as cores e o glifo da `Placa` |

## O palco

`Palco` é a raiz da janela. Ele desenha o tema antigo e o novo ao mesmo tempo enquanto a frente passa, e as células que voam por cima de tudo. Sem ele, o tema troca de uma vez e a pasta só acende. Com um leitor de tela ligado, o tema também troca de uma vez. Todo fundo do app que acompanha o tema usa `Chao`, e não uma cor fixa.

```no_run
use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_tokens::{ColorMode, radius};
use rookery_ui::{
    Chao, ComTema, FechouPrevia, Mosaico, Palco, Previa, migrar, trocar_modo,
};

struct Tela {
    mosaico: Entity<Mosaico>,
    previa: Entity<Previa>,
}

impl Tela {
    fn nova(mosaico: Entity<Mosaico>, cx: &mut Context<Self>) -> Self {
        let previa = cx.new(Previa::nova);
        cx.subscribe(&previa, |_, _, _: &FechouPrevia, _| println!("fechou")).detach();
        Self { mosaico, previa }
    }

    fn abrir(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(foto) = self.mosaico.read(cx).foto(indice) {
            self.previa.update(cx, |previa, cx| previa.abrir(foto, janela, cx));
        }
    }

    fn mover(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(foto) = self.mosaico.read(cx).foto(indice) {
            migrar(foto.origem(), "viagens", [foto.cor(); 3], janela, cx);
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(Chao::novo(|tema| tema.background.panel).raio(radius::PANEL))
            .child(self.mosaico.clone())
            .child(self.previa.clone())
    }
}

fn raiz(tela: Entity<Tela>, janela: &mut Window, cx: &mut Context<Palco>) -> Palco {
    if cx.tema().mode == ColorMode::Light {
        trocar_modo(cx, ColorMode::Dark);
    }
    Palco::novo(tela, janela, cx)
}
```

## Peças que são só movimento

| Peça | O que faz |
| :- | :- |
| `Tecer` | Um bloco novo nasce de fios que se cruzam. Embrulhe só o bloco novo: ele anima quando aparece na tela |
| `Fio` | Uma linha liga dois pontos do elemento em volta. `ao_encostar` avisa quando ela chega, e `cor` muda a cor |
| `Arco` | Quatro faixas de cor sobem pela base da janela. Só no claro |
| `Abertura` | O desenho da marca aparece aos poucos, a partir do `Lado` dito em `cabeca`, com uma frase embaixo |
| `Murmurio` | Um bando voa enquanto a imagem não fica pronta. Um por vez na tela |
| `Ninhada` | Os filhos saem do lugar do primeiro e pousam em colunas |
| `Canto` | Barras que seguem o volume do som. Com `Som::Parado`, a onda fica fixa, e `tempo` escreve o tempo ao lado |
| `Trinado` | Três peças pulam enquanto uma resposta não começa |

```no_run
use gpui::{IntoElement, ParentElement, Styled, div, point, px};
use rookery_tokens::neutral;
use rookery_ui::{Carga, Canto, Dobra, Eixo, Fila, Fio, Murmurio, Ramo, Som, Tecer, Trinado};

fn exemplos(volumes: Vec<f32>) -> impl IntoElement {
    let etiquetas = ["azul", "aves"].into_iter().fold(
        Fila::nova("etiquetas", Eixo::Deitado),
        |fila, nome| fila.peca(nome, neutral::N100, div().child(nome)),
    );
    div()
        .relative()
        .child(etiquetas)
        .child(Ramo::novo("pastas", Dobra::Aberta).child(div().child("Pantanal")))
        .child(Tecer::novo("bloco", div().child("Escreva aqui")))
        .child(
            Fio::novo("ligacao", point(px(0.0), px(0.0)), point(px(200.0), px(80.0)))
                .ao_encostar(|_, _| println!("ligadas")),
        )
        .child(Murmurio::novo("imagem", Carga::Esperando, "Passo 9 de 12", div()))
        .child(Canto::novo("som", "Canto da gralha", Som::Tocando, volumes).tempo("0:42"))
        .child(Trinado::novo("resposta", "Pensando", [neutral::N300, neutral::N450, neutral::N700]))
}
```
