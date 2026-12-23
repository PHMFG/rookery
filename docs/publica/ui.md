As peças da interface e o mosaico. Este pacote não lê banco nem disco: quem entrega os dados é o app.

# Começar

`iniciar` guarda as fontes, os atalhos e as cores do app. Chame uma vez, antes de abrir a janela. As cores vêm da `Marca`, e as peças nunca escrevem uma cor na tela.

```no_run
use gpui::App;
use rookery_tokens::{Marca, Modo};
use rookery_ui::{Glifo, iniciar, trocar_glifo, trocar_modo};

fn abrir(cx: &mut App) {
    iniciar(cx, Marca::NEUTRA, Modo::Claro).expect("as fontes vêm no pacote");
    trocar_glifo(
        cx,
        Glifo::novo([0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
    );
    trocar_modo(cx, Modo::Escuro);
}
```

# Dois jeitos de usar

- **Peça simples:** você cria a cada desenho e passa o estado. O app guarda o valor e troca quando a peça avisa. São `Botao`, `BotaoDeIcone`, `Interruptor`, `LinhaDeAjuste`, `MarcaDeSelecao`, `Segmentado`, `Abas`, `Etiqueta`, `ItemDeNavegacao`, `Propriedade`, `Trilha`, `Progresso`, `CartaoDeItem`, `AreaDeSoltar`, `Vazio`, `Moldura`, `Placa`, `Texto`, `Divisor`, `TituloDeGrupo` e `SuperficieFlutuante`.
- **Peça que lembra:** você cria uma vez com `cx.new` e guarda a `Entity`. Ela avisa por evento. São `Campo`, `CampoNumerico`, `Busca`, `Seletor`, `Menu`, `Dialogo`, `Avisos` e `Mosaico`.

Toda peça que responde a uma ação tem papel e nome para o leitor de tela, entra na ordem do Tab e mostra o anel quando o foco chega pelo teclado. Uma peça desativada pede o motivo, que aparece na dica.

`tema`, da característica `ComTema`, entrega as cores do modo atual em qualquer `App` ou `Context`, e `tinta` converte uma `Cor` para a tela. São para o app desenhar algo dele sem escrever cor.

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

# Texto

`Campo` cuida de cursor, seleção com mouse e teclado, acentos por composição, copiar, recortar, colar, desfazer e refazer. Texto colado com várias linhas vira uma linha só.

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

`Texto` é o texto que não se edita. `cortado` tira o fim quando não cabe, `cortado_no_meio` guarda o fim do nome, `mudo` deixa mais claro, e `id` serve quando dois textos iguais ficam lado a lado.
 A `Busca` de texto avisa a cada letra. A inteligente espera a pessoa parar de escrever. O atalho ⌘F só funciona se a janela responder à ação `acoes::Procurar` com `Busca::chamar`.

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

- **Menu:** `marcado` põe o sinal de escolhido, e `trocar_entradas` muda a lista. Setas andam, Enter escolhe, a primeira letra leva ao item, Esc fecha um nível de cada vez. `Menu::abrir_em` abre em um ponto, para o botão direito.
- **Diálogo:** prende o foco enquanto está aberto e devolve ao fechar. Com `Natureza::Apagar`, começa no Cancelar, e Enter em um campo não confirma. `Dialogo::conteudo` recebe um campo.
- **Aviso:** o comum some em 5 segundos, e o que oferece uma ação, em 10. O tempo para com o mouse em cima ou o foco dentro. `Aviso::andamento` fica até o app trocar ou fechar. `Aviso::erro` interrompe o leitor de tela para ser lido na hora.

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

`ferramenta` põe a busca e os botões no topo do painel, e `nivel` recua uma pasta dentro da outra.

A moldura se arruma pela largura da janela. Abaixo de 1120, o inspetor sai. Abaixo de 800, a barra também. Abaixo de 560, a placa vai para o topo. O que saiu volta por cima do painel com `por_cima`, e Esc ou um clique fora chama `ao_recolher`. `Quebra::da_largura` diz em qual faixa a janela está.

# Mosaico

O mosaico pede as imagens por um `Acervo`. A leitura roda fora da linha que desenha a tela, e só ficam na memória as imagens da tela e de meia tela para cada lado.

```no_run
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, SharedString};
use rookery_tokens::Cor;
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
            cor: Cor::hex(0x3A5F8A),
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

- **Escolher:** clique, ⌘ soma ou tira, shift estende, ⌘A pega tudo, Esc limpa. A `Selecao` guarda faixas, então escolher 100 mil itens não pesa.
- **Teclado:** o mosaico é uma parada só do Tab. Setas andam, Home e End vão às pontas, Enter abre, Espaço pede a prévia.
- **Arrastar:** dentro do app, quem recebe trata `ItensArrastados`, como o `ItemDeNavegacao::ao_receber`. Para soltar em outro app, `Mosaico::arrastar_arquivos` diz os caminhos.
- **Trocar o que aparece:** `trocar_acervo` mostra outra lista e limpa a seleção. Para guardar a escolha, monte a `Selecao` com as posições novas e passe por `trocar_selecao`.
- **Posição:** `revelar` traz um item para a tela. `rolagem`, `rolagem_maxima` e `rolar_ate` tratam a posição em pontos.
- **Colunas:** `trocar_coluna` muda a largura mínima, de 120 a 320.
- **Nome:** o leitor de tela lê `Acervo::nome`. Sem ele, lê a posição do item.

`Selecao` nasce com `nenhuma`, `so` ou `da_faixa`, muda com `juntar` e `tirar`, e se lê com `quantos`, `contem` e `indices`.

`Disposicao::calcular` arruma os quadros em colunas sem abrir janela, e `na_faixa` diz o que aparece entre duas alturas. Servem para testar e para montar outra lista com o mesmo desenho.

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
