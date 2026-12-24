---
version: alpha
name: Sistema byph
description: Interface de Magpie, Starling, Weaver e Finch no Mac. Valores do modo Magpie, tema claro. Os outros modos estão em tokens.json e no capítulo Colors.
colors:
  primary: "#005DFF"
  primary-hover: "#004AD1"
  on-primary: "#FFFFFF"
  accent-text: "#005DFF"
  accent-soft: "#EBF1FF"
  surface: "#FFFFFF"
  surface-inset: "#F5F5F5"
  surface-control: "#EFEFEF"
  surface-control-hover: "#E4E4E4"
  surface-inverse: "#131313"
  on-surface: "#131313"
  on-surface-medium: "#545454"
  on-surface-weak: "#696969"
  on-surface-inverse: "#FFFFFF"
  border-subtle: "#E4E4E4"
  border-strong: "#8A8A8A"
  error: "#C8102E"
  success: "#1A7A25"
  starling: "#8528FF"
  weaver: "#FFC100"
  finch: "#FF3D00"
  reserved-green: "#39C946"
typography:
  marca-grande:
    fontFamily: Sora
    fontSize: 128px
    fontWeight: 400
    lineHeight: 1.0
    letterSpacing: -0.08em
  marca-media:
    fontFamily: Sora
    fontSize: 48px
    fontWeight: 400
    lineHeight: 1.05
    letterSpacing: -0.08em
  marca-pequena:
    fontFamily: Sora
    fontSize: 18px
    fontWeight: 400
    lineHeight: 1.1
    letterSpacing: -0.08em
  titulo-g:
    fontFamily: Sora
    fontSize: 32px
    fontWeight: 400
    lineHeight: 1.2
    letterSpacing: -0.05em
  titulo-m:
    fontFamily: Sora
    fontSize: 20px
    fontWeight: 400
    lineHeight: 1.3
    letterSpacing: -0.04em
  titulo-p:
    fontFamily: Sora
    fontSize: 15px
    fontWeight: 600
    lineHeight: 1.333
    letterSpacing: -0.02em
  corpo-g:
    fontFamily: Sora
    fontSize: 15px
    fontWeight: 400
    lineHeight: 1.6
    letterSpacing: -0.01em
  corpo-m:
    fontFamily: Sora
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.385
    letterSpacing: -0.01em
  rotulo-m:
    fontFamily: Sora
    fontSize: 13px
    fontWeight: 600
    lineHeight: 1.385
    letterSpacing: -0.01em
  rotulo-p:
    fontFamily: Sora
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.333
    letterSpacing: 0em
rounded:
  celula: 4px
  controle: 8px
  flutuante: 12px
  painel: 16px
  janela: 24px
spacing:
  e2: 2px
  e4: 4px
  e8: 8px
  e12: 12px
  e16: 16px
  e24: 24px
  e32: 32px
components:
  janela:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.janela}"
    padding: 8px
  painel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    rounded: "{rounded.painel}"
  botao-primario:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.rotulo-m}"
    rounded: "{rounded.controle}"
    height: 28px
  botao-primario-hover:
    backgroundColor: "{colors.primary-hover}"
    textColor: "{colors.on-primary}"
  botao-secundario:
    backgroundColor: "{colors.surface-control}"
    textColor: "{colors.on-surface}"
    typography: "{typography.rotulo-m}"
    rounded: "{rounded.controle}"
    height: 28px
  botao-secundario-hover:
    backgroundColor: "{colors.surface-control-hover}"
    textColor: "{colors.on-surface}"
  campo:
    backgroundColor: "{colors.surface-control}"
    textColor: "{colors.on-surface-weak}"
    typography: "{typography.corpo-m}"
    rounded: "{rounded.controle}"
    height: 28px
  campo-hover:
    backgroundColor: "{colors.surface-control-hover}"
    textColor: "{colors.on-surface-medium}"
  etiqueta-removivel:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.accent-text}"
    typography: "{typography.rotulo-p}"
    rounded: "{rounded.celula}"
    height: 20px
  dica:
    backgroundColor: "{colors.surface-inverse}"
    textColor: "{colors.on-surface-inverse}"
    typography: "{typography.rotulo-p}"
    rounded: "{rounded.controle}"
    height: 28px
---

# Livro de regras da interface byph

Este livro diz como construir a interface de Magpie, Starling, Weaver e Finch. Foi escrito para um agente de IA implementar uma tela sem ver o Figma. Versão 1, de 22/12/2026.

## Como usar este livro

1. Leia "Leis" e "Overview" inteiros. Depois leia só os capítulos da peça que você vai fazer.
2. Pegue os valores em `tokens.json`. Nunca copie um número ou uma cor para o código da tela.
3. Procure a peça em "Components". Se ela existe, use. Se não existe, siga "Quando falta uma peça".
4. Antes de entregar, passe pela "Lista de conferência", no fim.

**Força das palavras.** "Deve" e "não pode" são obrigatórios. "Prefira" admite exceção, escrita no código com o motivo.

**Quem manda quando há conflito.** Pedido novo do ph; depois este livro; depois `tokens.json`; depois o Figma; por último, as convenções do macOS. Se dois deles se contradizem, pare e pergunte.

**O que já foi decidido.** `[ph]` marca o que o ph decidiu. `[proposta]` marca o que o Claude propôs e o ph ainda não aprovou. Implemente as propostas como estão, mas isole-as em tokens ou em um só componente, porque podem mudar. Regra sem marca segue de uma norma citada ou das medidas dos componentes.

| Tema | Situação |
|---|---|
| Nomes e papéis dos quatro apps | [ph] |
| Azul do Magpie, roxo do Starling, amarelo do Weaver | [ph] |
| Laranja do Finch, #FF3D00 | [proposta], cor em reserva |
| Sora, com a marca em minúsculas e letras juntas | [ph] |
| Bordas redondas com dither; cores chapadas; nenhum gradiente | [ph] |
| Mesmos componentes nos quatro apps | [ph] |
| Ícones em pixel, versão 1, 9 × 9 | [ph] |
| No claro, janela inteira na cor do app | [ph], aprovado em 22/12 |
| Moldura como ícone do aplicativo Magpie e trama como ícone do Weaver; não são a logo | [ph] |
| No escuro, cor do app na placa da marca, moldura e barra lateral em cinza puxado para ela, painel em cinza neutro | [ph], aprovado em 22/12 no Magpie e no Weaver |
| Escala de raios 24, 16, 12, 8, 4 | [proposta] |
| Animações do capítulo "Motion" | [ph], aprovadas em 22/12 |
| Tudo em Rust, menos de 100 MB por app | [ph] |

## Leis

Estas dez regras valem em toda tela, sem exceção.

1. **Cor chapada.** Todo preenchimento é uma cor só. Não pode haver gradiente, brilho, vidro ou desfoque. [ph]
2. **Passagem é dither.** Quando uma cor precisa virar outra, ela vira em células quadradas, cada uma com uma das duas cores. Não pode haver cor intermediária nem célula meio transparente. [ph]
3. **Canto redondo por fora, célula reta por dentro.** O recipiente é redondo. A célula é quadrada. [ph]
4. **Só cinco raios:** 24, 16, 12, 8 e 4. O anel de foco é a exceção: ele acompanha a peça, 4 para fora.
5. **Uma janela, uma cor de app.** A cor de outro app só aparece no glifo dele, no botão que leva até ele ou no Finch.
6. **O conteúdo é o mais colorido do painel.** O painel é neutro para não competir com fotos e textos da pessoa.
7. **Só flutua o que está por cima.** Sombra existe em menu, aviso, diálogo e janela da extensão. Botão, cartão e painel não têm sombra.
8. **Um botão primário por painel.**
9. **A resposta vem antes do movimento.** O clique vale no primeiro quadro. A animação é consequência e nunca atrasa a próxima ação.
10. **Nada depende só de cor.** Erro tem texto. Item ativo muda fundo e peso. Item selecionado tem anel e glifo.

## Overview

Quatro ferramentas locais para uma pessoa que cria, com nomes de pássaros. A aparência é moderna e um pouco futurista, com a precisão de uma máquina feita de quadradinhos. É compacta, porque a pessoa quer ver muitas coisas ao mesmo tempo.

| App | O que faz | Cor | Glifo 5 × 5 |
|---|---|---|---|
| **magpie** | guarda e acha referências; tem pesquisa por significado | azul | moldura com um ponto |
| **starling** | gera imagens com modelos locais, no formato .plume | roxo | estrela |
| **weaver** | notas locais, em linha, blocos ou grade | amarelo | trama |
| **finch** | assistente que usa os outros três | laranja e o arco da família | losango |

Desenho dos glifos, em que `#` é célula cheia:

```
magpie   starling  weaver   finch
#####    #.#.#     .#.#.    ..#..
#...#    .###.     #####    .###.
#.#.#    #####     .#.#.    #####
#...#    .###.     #####    .###.
#####    #.#.#     .#.#.    ..#..
```

**Trocar de app é trocar o modo.** A tela é a mesma; mudam a cor, o nome e o glifo. Não pode existir um componente "do Magpie" com raio ou altura diferente.

## Colors

As cores têm três camadas: `base` tem os valores; `app` escolhe a família de cor; `tema` escolhe claro ou escuro. A tela só usa nomes de `app` e `tema`, nunca de `base`. As exceções são o arco do Finch e o glifo de outro app.

### Cor do app

| Token | magpie | starling | weaver | finch |
|---|---|---|---|---|
| `app/acento` | #005DFF | #8528FF | #FFC100 | #FF3D00 |
| `app/acento-hover` | #004AD1 | #6B12E0 | #EBAF00 | #F03900 |
| `app/sobre-acento` | #FFFFFF | #FFFFFF | #0A0A0A | #0A0A0A |
| `app/sobre-acento-medio` | #FFFFFF a 90% | #FFFFFF a 90% | #0A0A0A a 80% | #0A0A0A a 90% |
| `app/sobre-acento-hover` | #FFFFFF a 14% | #FFFFFF a 14% | #0A0A0A a 10% | #0A0A0A a 10% |
| `app/texto-no-claro` | #005DFF | #8528FF | #7A5800 | #C22E00 |
| `app/texto-no-escuro` | #7DA9FF | #BE92FF | #FFC100 | #FF8A66 |
| `app/suave-no-claro` | #EBF1FF | #F0E6FF | #FFF1C2 | #FFE8E0 |
| `app/suave-no-escuro` | #0B2354 | #2F1257 | #3D2E00 | #4A1502 |

### Cor do tema

| Token | Claro | Escuro | Uso |
|---|---|---|---|
| `fundo/painel` | #FFFFFF | #1A1A1A | painel |
| `fundo/recuo` | #F5F5F5 | #222222 | bloco dentro do painel |
| `fundo/controle` | #EFEFEF | #2C2C2C | botão secundário, campo, etiqueta |
| `fundo/controle-hover` | #E4E4E4 | #393939 | os mesmos, com o mouse |
| `fundo/flutuante` | #FFFFFF | #222222 | menu, aviso, diálogo |
| `fundo/inverso` | #131313 | #FFFFFF | dica |
| `texto/forte` | #131313 | #FFFFFF | título, valor, rótulo |
| `texto/medio` | #545454 | #BDBDBD | explicação, texto em hover |
| `texto/fraco` | #696969 | #9A9A9A | contagem, formato, exemplo de campo |
| `texto/inverso` | #FFFFFF | #131313 | texto sobre `fundo/inverso` |
| `borda/sutil` | #E4E4E4 | #333333 | divisor, contorno do flutuante |
| `borda/forte` | #8A8A8A | #8A8A8A | caixa vazia, trilho desligado |
| `borda/amostra` | #131313 | #8A8A8A | contorno de amostra de cor quase preta |
| `selo/fundo` | #131313 | #131313 | selo sobre foto |
| `selo/texto` | #FFFFFF | #FFFFFF | texto do selo |
| `fundo/veu` | #0A0A0A a 45% | #0A0A0A a 45% | atrás do diálogo |
| `sinal/erro` | #C8102E | #FF7D8A | erro, ação que apaga |
| `sinal/ok` | #1A7A25 | #39C946 | confirmação escrita |
| `acento/texto` | `app/texto-no-claro` | `app/texto-no-escuro` | link, ícone ativo, medidor |
| `acento/suave` | `app/suave-no-claro` | `app/suave-no-escuro` | busca inteligente, etiqueta removível |

### O escuro

No escuro, a janela deixa de ser colorida. A moldura e a barra lateral são um cinza levemente puxado para a cor do app, mais claro que o painel. O painel é um cinza neutro, mais escuro. A cor exata fica na placa da marca. Regra e valores aprovados em 22/12 no Magpie e no Weaver [ph]. O Starling e o Finch seguem a mesma conta, mas ainda não têm telas no escuro [proposta].

| Degrau | magpie | starling | weaver | finch |
|---|---|---|---|---|
| cinza 1 | #252A33 | #2A2832 | #2E2A20 | #322724 |
| cinza 2 | #2F343E | #34323D | #38342A | #3D312E |
| cinza 3 | #393F48 | #3F3D47 | #433E34 | #473B38 |

| Token | Claro | Escuro | Uso |
|---|---|---|---|
| `chassi/fundo` | `app/acento` | cinza 1 | moldura e barra lateral |
| `chassi/texto` | `app/sobre-acento` | #FFFFFF | texto, ícone e foco sobre o chassi |
| `chassi/texto-medio` | `app/sobre-acento-medio` | #BDBDBD | contagem sobre o chassi |
| `chassi/hover` | `app/sobre-acento-hover` | cinza 2 | item com o mouse |
| `chassi/contorno` | `app/acento` | cinza 1 | contorno de 1 em painel e inspetor; some no chassi |
| `chassi/ativo` | #FFFFFF | cinza 3 | item escolhido na barra lateral |
| `chassi/ativo-contagem` | #696969 | #BDBDBD | contagem do item escolhido |

- A placa da marca usa `app/acento` nos dois temas. No claro, ela some na cor da janela.
- Cinza com cor só no chassi. Painel, bloco, controle, menu e diálogo usam cinza neutro. Não pode haver preto puro em fundo.
- O chassi deve ser sempre mais claro que o painel.
- O cinza é uma cor chapada. Não misture a cor do app por cima com transparência.
- No Finch, o arco não aparece no escuro. [proposta]

### Onde cada cor entra

- **`app/acento`**: placa da marca, chassi da janela no claro, botão primário, interruptor ligado, marca de seleção, etiqueta ativa.
- **`app/sobre-acento`**: todo texto e ícone sobre `app/acento`. É branco no Magpie e no Starling e preto no Weaver e no Finch.
- **`acento/texto`**: texto ou ícone colorido sobre o painel. Não use `app/acento` para isso: o amarelo sobre branco tem 1,6:1.
- **Neutros**: todo o resto.

### Contraste

Texto deve ter 4,5:1 e forma que informa deve ter 3:1 ([WCAG 2.2](https://www.w3.org/TR/WCAG22/)). Medidas dos pares do sistema:

| Par | magpie | starling | weaver | finch |
|---|---|---|---|---|
| `sobre-acento` em `acento` | 5,2 | 5,6 | 12,1 | 5,6 |
| `acento/texto` no painel claro | 5,2 | 5,6 | 6,5 | 5,7 |
| `acento/texto` em `acento/suave` claro | 4,6 | 4,7 | 5,8 | 4,9 |
| `acento/texto` no painel escuro | 7,5 | 7,3 | 10,7 | 7,5 |
| `texto/forte` no painel escuro | 17,4 | 17,4 | 17,4 | 17,4 |
| `texto/fraco` no painel escuro | 6,2 | 6,2 | 6,2 | 6,2 |
| `texto/fraco` em `fundo/controle` escuro | 5,0 | 5,0 | 5,0 | 5,0 |
| `chassi/texto` no chassi escuro | 14,4 | 14,5 | 14,3 | 14,5 |
| `chassi/texto-medio` no chassi escuro | 7,7 | 7,7 | 7,6 | 7,7 |

- `texto/fraco` não pode ficar sobre `fundo/controle-hover` em nenhum tema: dá 4,3 no claro e 4,1 no escuro. Em hover, o texto fraco passa a `texto/medio`.
- `borda/forte` não pode ser a única marca de algo sobre `fundo/controle-hover` (2,7).
- No Finch, erro e cor do app são parecidos. O erro deve vir com o ícone `aviso` e uma frase.

### O arco do Finch

O Finch reúne os outros três, então a base da janela dele mostra as cores da família, em faixas chapadas. [proposta]

- No claro, o chassi é `laranja/500`. As faixas ocupam os 42% de baixo da janela.
- De cima para baixo: `amarelo/500`, `verde/400`, `azul/500`, `roxo/500`.
- Cada faixa entra na anterior por células de 4 px, com a matriz do capítulo "Dither". Para a célula no centro `y`, com o arco indo de `y0` até a base `h`:

```
u  = (y - y0) / (h - y0) * 4.5
f  = piso(u)
r  = u - f
faixa = min(4, f + (1 se max(0, (r - 0.35) / 0.65) > bayer(x, y), senão 0))
faixa 0 = laranja, 1 = amarelo, 2 = verde, 3 = azul, 4 = roxo
```

- Não pode haver texto nem ícone sobre as faixas. Se a barra lateral for longa, as faixas começam abaixo do último item.
- O arco só existe no chassi do Finch. Não vai em botão, ícone ou painel.

## Typography

Sora em tudo, nos pesos 400 e 600. Use só esses dois e embuta a fonte no app.

| Estilo | Tamanho | Peso | Altura da linha | Entre letras | Uso |
|---|---|---|---|---|---|
| `marca/grande` | 128 | 400 | 1.0 | -8% | cartaz e abertura |
| `marca/media` | 48 | 400 | 1.05 | -8% | capa de seção da marca |
| `marca/pequena` | 18 | 400 | 1.1 | -8% | nome do app na barra lateral |
| `titulo/g` | 32 | 400 | 1.2 | -5% | título de página, em minúsculas |
| `titulo/m` | 20 | 400 | 1.3 | -4% | título de diálogo |
| `titulo/p` | 15 | 600 | 1.333 | -2% | nome do item no inspetor, título do painel |
| `corpo/g` | 15 | 400 | 1.6 | -1% | leitura longa, conversa |
| `corpo/m` | 13 | 400 | 1.385 | -1% | texto da interface |
| `rotulo/m` | 13 | 600 | 1.385 | -1% | botão, item ativo |
| `rotulo/p` | 12 | 400 | 1.333 | 0% | contagem, legenda, etiqueta |

- Os nomes dos apps são sempre em minúsculas quando aparecem como marca. Em frase, têm inicial maiúscula: "Enviar para o Starling".
- `titulo/g` e `marca/*` ficam em minúsculas. Todo o resto usa frase normal, com maiúscula só no começo.
- Não pode haver texto inteiro em maiúsculas, itálico na interface ou sublinhado fora de link.
- Números que mudam (contagem, tamanho, progresso) usam algarismos de largura igual, se a fonte tiver o recurso `tnum`. Se não tiver, reserve a largura do maior valor.
- Texto que não cabe em uma linha termina em reticências, e a dica mostra o texto todo. Em nome de arquivo, corte no meio para manter a extensão.
- Leitura longa: no máximo 70 letras por linha.
- O texto padrão tem 13, igual ao padrão da Apple para o Mac. O menor tem 12, e o mínimo dela é 10 ([Apple](https://developer.apple.com/design/human-interface-guidelines/accessibility)). O app deve oferecer ajuste de tamanho de 100% a 200%, com Cmd + e Cmd −. [proposta]

### Texto ao lado de ícone

- O texto precisa parecer centrado no ícone, e não ficar pequeno perto dele. [ph]
- Alinhe pela linha de base, não pela caixa do texto. Em texto de 12 e 13, a linha de base fica 4 px abaixo do centro do ícone. Em `titulo/p`, 5 px. Assim o centro do ícone cai entre o meio das minúsculas e o meio das maiúsculas. [proposta]
- Rótulo e contagem na mesma linha têm a mesma linha de base.
- O nome do app só tem minúsculas. Por isso o glifo desce 1,5 px em relação ao centro da linha e fica no meio delas.

## Layout

### A janela

```
┌ chassi: chassi/fundo, raio 24, respiro 8 ───────────────────┐
│ barra lateral │ painel                        │ inspetor    │
│ 184           │ cresce                        │ 240         │
│ placa no topo │ fundo/painel, raio 16         │ raio 16     │
└───────────────┴───────────────────────────────┴─────────────┘
   entre colunas: 8
```

- A barra lateral não tem fundo próprio: ela é o chassi. No topo dela fica a Placa da marca, com os botões da janela, o nome e o glifo.
- O painel tem uma barra de ferramentas de 44 no topo: respiro 8 e controles de 28.
- O inspetor mostra o item escolhido. Sem escolha, mostra o resumo do lugar atual. Nunca fica vazio.

### Espaços

Só estes valores: 2, 4, 8, 12, 16, 24, 32. O segundo nível da barra lateral recua 20 porque começa onde o ícone de cima acaba: é a largura do ícone, não um espaço.

| Valor | Onde |
|---|---|
| 2 | entre células do medidor e entre botões colados |
| 4 | entre ícone e texto; dentro de menu e segmentado; entre etiquetas |
| 8 | entre controles; dentro da janela; entre painéis |
| 12 | entre cartões; dentro de botão com texto |
| 16 | dentro de painel com texto e de diálogo |
| 24 | entre grupos do inspetor |
| 32 | entre seções de página |

### Alturas

20 em etiqueta e ícone; 28 em botão, campo e item; 36 em botão de diálogo e de abertura e em linha de tabela; 44 na barra de ferramentas e no aviso. Fora da escala: 24 na Propriedade, que só mostra um dado, e 50 na Linha de ajuste, que tem duas linhas de texto. Bloco e área de texto crescem com o conteúdo.

### Larguras da janela

| Largura | O que muda |
|---|---|
| 1120 ou mais | três colunas |
| 800 a 1119 | o inspetor se recolhe e abre por cima do painel, com `flutua` |
| 560 a 799 | a barra lateral também se recolhe, com o botão `barra` |
| 344 a 559 | janela compacta: placa da marca no topo, com 44 de altura, busca e grade de duas colunas |

A menor janela é 344 × 480. Recolher uma coluna não pode apagar a escolha nem a posição da rolagem. [proposta]

### Grade de itens

Mosaico com colunas de largura igual e altura livre, espaço 12. O número de colunas é `piso((largura + 12) / (alvo + 12))`, em que `alvo` vai de 120 a 320 pelo deslizante e começa em 180. A foto mantém a proporção original.

## Dispositivo

O alvo é o Mac, com mouse ou trackpad e teclado. [proposta: leitura do pedido "pense no dispositivo"]

### Janela do macOS

- Use os três botões nativos da janela, com a barra de título transparente. Os círculos do Figma só marcam o lugar: o primeiro começa em x 16 e o centro fica em y 22. A Apple recomenda não recriar moldura e controles de janela ([Apple](https://developer.apple.com/design/human-interface-guidelines/windows)).
- O raio 24 é o do desenho. Se o sistema impuser outro raio à janela, aceite-o e calcule o do painel como `raio da janela − 8`.
- Em tela cheia, a janela perde o raio e os painéis mantêm 16.
- A janela se move ao arrastar qualquer parte vazia do chassi ou da barra de ferramentas.
- Janela inativa: o chassi mantém a cor, o anel e a marca de seleção passam a `borda/forte`, e as animações de espera param. [proposta]
- Guarde tamanho, posição, colunas abertas e tema ao fechar.

### Barra de menus

Toda ação do app também está na barra de menus, nesta ordem: nome do app, Arquivo, Editar, Formatar, Visualizar, menus próprios, Janela, Ajuda ([Apple](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar)). Tire "Formatar" onde não há texto para formatar.

### Teclado

| Tecla | Ação |
|---|---|
| Tab e Shift Tab | próximo e anterior controle |
| setas | andar dentro de lista, grade, menu e segmentado |
| Espaço | prévia rápida do item; ligar ou desligar |
| Enter | abrir; confirmar o botão primário, salvo se ele apaga algo |
| Esc | fecha a coisa mais recente: menu, diálogo, busca, seleção |
| Cmd F | busca; de novo, liga a pesquisa inteligente |
| Cmd N, Cmd W, Cmd Z, Cmd , | novo, fechar, desfazer, ajustes |
| Delete | manda para a lixeira, com desfazer |

- O anel de foco só aparece quando a pessoa usa o teclado, exceto em campos, que sempre o mostram.
- Todo controle deve ser alcançado pelo teclado. A ordem é a da leitura: barra lateral, ferramentas, conteúdo, inspetor.
- Não troque o sentido de um atalho do sistema.

### Mouse e trackpad

- A menor área clicável é 24 × 24 ([WCAG](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)). O interruptor, a caixa e o fechar da etiqueta têm desenho menor: estenda a área invisível até 24, sem invadir a vizinha.
- Hover só acrescenta. O que aparece com o mouse também existe no menu de contexto e na barra de menus.
- Todo item tem menu de contexto. Clique duplo abre. Arrastar move, e com Option copia.
- Pinça muda o tamanho das miniaturas.
- Em Mac com tela sensível ao toque, a área clicável cresce para 44 quando a entrada é o dedo; o desenho não muda. [proposta]

### Telas

- Todas as medidas são em pontos. Uma célula deve cair em pixels inteiros: com escala fracionada, arredonde a célula para o número inteiro de pixels físicos mais próximo.
- Imagens de dither e ícones ampliam pelo vizinho mais próximo, sem suavização.
- Siga o tema do sistema por padrão, com opção de fixar claro ou escuro.

### Ajustes de acessibilidade do sistema

| Ajuste | Resposta |
|---|---|
| Reduzir movimento | toda animação vira troca imediata; a espera vira texto parado |
| Aumentar contraste | `texto/fraco` vira `texto/medio`; `borda/sutil` vira `borda/forte`; painéis ganham contorno de 1 |
| Reduzir transparência | nada muda, porque o sistema não usa transparência de fundo |
| VoiceOver | todo controle tem nome, papel e estado; a imagem usa o nome do arquivo e as etiquetas |

## Elevation & Depth

A profundidade vem da troca de tom. São três efeitos no sistema inteiro:

| Efeito | Valor | Onde |
|---|---|---|
| `foco` | anel de 2 em `acento/texto`, afastado 2 pela cor do painel | foco do teclado e item selecionado |
| `flutua` | sombra 0 2 4 preto a 8% e 0 16 40 −8 preto a 18%, com contorno de 1 em `borda/sutil` | menu, lista do seletor, aviso, diálogo, extensão |
| dither | células chapadas, no capítulo "Dither" | movimento, imagem de marca, borda de soltar, ponta do progresso |

Sobre o chassi, o foco é um contorno interno de 2 em `chassi/texto`, porque o anel comum sumiria na cor.

Ordem das camadas, de baixo para cima: chassi; painel; conteúdo; barra de rolagem; inspetor recolhido; véu; diálogo; menu; aviso; dica.

## Shapes

| Raio | Nome | Peças |
|---|---|---|
| 24 | `raio/janela` | janela |
| 16 | `raio/painel` | painel, inspetor, diálogo, área de soltar |
| 12 | `raio/flutuante` | menu, aviso, painel de opções |
| 8 | `raio/controle` | botão, campo, cartão, item de lista, dica |
| 4 | `raio/celula` | etiqueta, caixa, opção do segmentado, célula do medidor |

**Conta das curvas.** Quando duas bordas são vizinhas, o raio de fora é o de dentro mais o respiro: 24 = 16 + 8, 16 = 8 + 8, 12 = 8 + 4, 8 = 4 + 4. É o princípio dos [cantos concêntricos da Apple](https://developer.apple.com/documentation/swiftui/concentricrectangle). Com respiro maior que 8, a peça usa o raio da própria função.

- O anel de foco fica 4 para fora, então tem o raio da peça mais 4.
- Não pode haver pílula, círculo nem canto reto em recipiente. O ícone de pessoa também usa raio 8 ou 4.
- Imagem que ocupa toda a largura do painel usa raio 8, com respiro 8.
- O interruptor tem raio 8 em altura 20; a chave tem raio 4 em 12.

## Dither

O dither é a textura da marca e a matéria do movimento.

### A célula

Toda célula em movimento tem 4 × 4 px, do botão à janela inteira. O tamanho único é pedido do ph [ph], e o valor 4 foi aprovado com as animações. O ícone parado usa célula de 2 px, a metade exata.

A frente é a faixa em que a cor de antes e a de depois se misturam. Só ela é desenhada em células. Atrás e adiante, a peça é um retângulo liso.

| Frente | Onde |
|---|---|
| 4 células | interruptor, marca, progresso, anel do clique, exclusão |
| 6 células | borda de soltar, cada faixa do arco |
| 8 células | botão, campo, cartão, menu, painel |
| 16 células | janela inteira |

A grade começa no canto superior esquerdo da peça. Célula que voa anda de 4 em 4 px. [ph] Falta medir o desempenho no Mac.

### A ordem

A matriz de Bayer 8 × 8 decide que célula acende antes. `bayer(x, y) = (M[y mod 8][x mod 8] + 0.5) / 64`, em que x e y são a coluna e a linha da célula:

```
 0 32  8 40  2 34 10 42
48 16 56 24 50 18 58 26
12 44  4 36 14 46  6 38
60 28 52 20 62 30 54 22
 3 35 11 43  1 33  9 41
51 19 59 27 49 17 57 25
15 47  7 39 13 45  5 37
63 31 55 23 61 29 53 21
```

### O canto

A célula cujo centro cai fora da forma redonda não é desenhada. Se a biblioteca recorta em canto redondo, recorte as células. Se não recorta, a cor de baixo aparece no degrau, e ela já tem a curva certa.

### Imagem de marca

- A foto recortada vira uma grade de mini glifos em preto e branco sobre a cor do app. Tons escuros usam o glifo do app; tons claros usam ponto, anel e cruz.
- É um PNG pronto, por app e por tamanho. Não é calculado na hora.
- Só aparece na primeira abertura, na tela Sobre, no site e em cartaz. Não vai atrás de conteúdo.

### O que não fazer

- Aplicar dither sobre a foto da pessoa, sobre texto ou como fundo de painel. O menu que fecha é a exceção: ele sai inteiro, com o texto.
- Usar ruído aleatório no lugar da matriz.
- Deixar dither parado em botão, campo ou cartão. Em repouso, a peça é lisa. As exceções são a borda de soltar e a ponta do progresso.
- Confundir com a trama dos ícones: aquela é um xadrez fixo, de uma célula do ícone, e significa pesquisa por significado.

## Motion

Há dois jeitos de mover, e cada peça usa um só. Cor e desenho em pixel mudam em células, em batidas. Foto, cartão, painel, aviso e chave não são feitos de pixel: andam de forma contínua, passam um pouco do ponto e voltam [ph]. As cores são sempre chapadas. São 32 movimentos em seis gestos, animados e desenhados etapa por etapa na página "Regras · movimento" do Figma. Cor chapada, tamanho único de célula e uso de curvas são pedidos do ph [ph]; os valores e os movimentos foram aprovados em 22/12 [ph].

### Como aplicar

1. Ache a peça e o evento na tabela "Qual movimento usar". Se não estiver lá, a peça troca de uma vez.
2. Divida a peça em células de 4 px e meça `D`, a distância de cada célula até a origem, em células: a borda, o ponto tocado ou o começo do contorno.
3. Escolha a curva pela tabela "As curvas" e calcule a ordem de cada célula com a conta abaixo.
4. A cada batida, troque a cor das células que já passaram na conta. Se a peça inteira anda, não use batida nem arredonde: anime posição, largura, altura e raio em todos os quadros da tela, com `curva/mola`.
5. Na última batida, tire as células e desenhe a peça lisa, no estado final.
6. Se a pessoa inverter no meio, volte a partir da batida atual. O comando roda na hora do clique e nunca espera o movimento.

```
N       = total de batidas do movimento
F       = largura da frente, em células (4, 6, 8 ou 16)
p       = curva(batida / N)             caminho andado, de 0 a 1
ordem   = (D(x, y) + F * bayer(x, y)) / (maior D + F)
trocou  = ordem < p

peça que anda, a cada quadro da tela:
posição = início + (fim - início) * mola(tempo / duração)
```

### As curvas

| Curva | Valor | Quando usar e por quê |
|---|---|---|
| `curva/s` | cubic-bezier(0.5, 0, 0.35, 1) | Começa suave, acelera no meio e termina suave. Uma cor, um desenho em células ou a tela inteira muda de estado. É a curva padrão das células. |
| `curva/freada` | cubic-bezier(0.2, 0.7, 0.3, 1) | Começa rápido e termina suave. Algo entra na tela ou responde à mão: hover, clique, menu, erro, texto que aparece. O começo rápido mostra que o app ouviu; o fim suave dá tempo de ler. |
| `curva/arrancada` | cubic-bezier(0.8, 0, 0.9, 0.2) | Começa suave e termina rápido. Algo vai embora de vez: item excluído, aviso que sai. O começo suave avisa o que vai sumir. O fim rápido libera a tela. |
| `curva/mola` | cubic-bezier(0.3, 0.3, 0.3, 1.4) | Corre, passa cerca de 8% do ponto e volta. Uma foto, um cartão ou um aviso muda de lugar ou de tamanho. A volta dá peso à peça e mostra onde ela para. |
| `curva/mola-curta` | cubic-bezier(0.3, 0.3, 0.3, 1.2) | Igual à mola, mas passa só 3%. Para peça com pouca folga em volta, como o painel que recolhe a barra lateral. |

- Na dúvida, use `curva/s` para células e `curva/mola` para peça que anda.
- Não use velocidade constante. A exceção é a peça que segue a mão, como arrastar, deslizante e rolagem: ela não tem curva nem animação.
- A mola passa do ponto uma vez só. Em percurso maior que 140 px, limite a passagem a 12 px. A peça nunca encosta na borda do recipiente.
- A curva muda o quanto se anda por batida. Ela não muda o tamanho da célula, o tempo da batida nem cria cor intermediária.
- A mesma divisão existe no [Material Design](https://raw.githubusercontent.com/material-components/material-components-android/master/docs/theming/Motion.md) e no [Carbon, da IBM](https://carbondesignsystem.com/elements/motion/overview/): uma curva para o que fica na tela, uma para o que entra e uma para o que sai.

### Tempos

Uma batida dura 1/30 de segundo: 2 quadros em tela de 60 Hz, 4 em tela de 120 Hz. O movimento precisa ser percebido: não use tempos menores que estes. Os valores foram aprovados em 22/12 [ph].

| Token | Valor | Uso |
|---|---|---|
| `tempo/texto` | 6 batidas, 200 ms | texto, ícone, dica e contagem que entram |
| `tempo/resposta` | 10 batidas, 333 ms | hover, aviso que sobe, recolher painel, menu que fecha |
| `tempo/troca` | 14 batidas, 467 ms | ligar, escolher, abrir menu, abrir pasta |
| `tempo/aviso` | 14 batidas, 467 ms | clique, erro, soltar |
| `tempo/deslize` | 12 batidas, 400 ms | foto e cartão que mudam de lugar ou de tamanho |
| `tempo/conteudo` | 25 batidas, 833 ms | imagem, busca, item que sai, bloco novo |
| `tempo/travessia` | 36 batidas, 1200 ms | mover para pasta, ir a outro app, tema |
| `tempo/marca` | 64 batidas, 2133 ms | abertura e arco |
| `tempo/espera` | 84 batidas, 2800 ms | uma volta da espera |

### Qual movimento usar

| Peça | Evento principal | Outro evento |
|---|---|---|
| Botão e Botão de ícone | hover: Varredura | clique: Bicada |
| Item de menu e navegação | hover: Varredura | clique: Bicada |
| Aba e Segmentado | trocar: Salto | hover: Varredura |
| Interruptor | trocar: Rastro | nenhum |
| Menu | abrir: Desdobrar | fechar: Desdobrar ao contrário |
| Seletor, Diálogo, Dica | abrir: Desdobrar | fechar: some de uma vez |
| Marca de seleção | marcar: Pouso | desmarcar: some de uma vez |
| Campo e Área de texto | erro: Alerta | hover e foco: troca de uma vez |
| Busca | modo inteligente: Farejar | texto comum: sem animação |
| Amostra de cor e Propriedade | copiar: Eco | nenhum |
| Estrela de favorito | marcar: Brilho | desmarcar: troca de uma vez |
| Cartão de item | carregar: Chegada | escolher: Pouso |
| Cartão de item | abrir: Mergulho | excluir: Desfiar |
| Cartão de item | mover: Migração | arrastar vários: Bando |
| Grade de itens | trocar visualização: Formação | esperar: Respirar |
| Pasta na barra lateral | abrir: Ramo | receber arquivo: Ninho |
| Área de soltar | arquivo em cima: Ninho | nenhum |
| Aviso | entrar e sair: Poleiro | progresso: Voo medido |
| Janela | recolher lateral: Asa | trocar tema: Anoitecer |
| Bloco do Weaver | inserir: Tecer | excluir: Desfiar |
| Notas do Weaver | ligar: Fio | nenhum |
| Imagem no Starling | gerar: Murmúrio | variar: Ninhada |
| Finch | abrir: Arco | pensar: Trinado |
| Som | tocar e ditar: Canto | nenhum |
| Entre apps | enviar: Revoada | primeira vez: Abertura |

### Gesto: varrer

Uma frente de células atravessa a peça em linha reta. Use quando algo muda de estado ou de conteúdo.

**Varredura.** Resposta: 10 batidas. **Curva:** freada. **Quando:** o mouse entra na peça. **Como:** A frente parte do lado por onde o mouse entrou e troca a cor de fundo pela cor de hover. Já na primeira batida ela cobre um bom pedaço, e por isso o botão parece responder na hora. Quando o mouse sai, a cor de antes volta a partir do lado da saída. **Onde:** Botão, Botão de ícone, Item de menu, Aba, Item de navegação, Seletor. **Onde não:** Cartão com foto, Campo e linha de tabela: ali o hover troca a cor de uma vez. Frente: 8 células. **Movimento reduzido:** a cor troca de uma vez.

**Rastro.** Troca: 14 batidas. **Curva:** curva S na cor, mola na chave. **Quando:** a pessoa liga ou desliga. **Como:** A chave desliza de forma contínua, passa um pouco do ponto e volta. A cor vem atrás dela, em células. Para desligar, tudo volta na ordem inversa. **Onde:** Interruptor e Linha de ajuste. **Onde não:** Deslizante: ele segue a mão, sem animação. Frente: 4 células. **Movimento reduzido:** a chave aparece na posição final.

**Chegada.** Conteúdo: 25 batidas. **Curva:** freada. **Quando:** a miniatura terminou de carregar. **Como:** Antes, o cartão tem a cor principal da foto. A frente anda do canto superior esquerdo ao inferior direito e abre a foto. Cada cartão começa 3 batidas depois do anterior, até o sexto; os demais começam junto com ele. **Onde:** Cartão de item, imagem do inspetor, capa de página no Weaver. **Onde não:** Foto que já está na memória: ela aparece pronta. Também não anima durante a rolagem. Frente: 8 células. **Movimento reduzido:** a foto aparece pronta.

**Farejar.** Conteúdo: 25 na busca e 25 no resultado. **Curva:** curva S na busca, freada no resultado. **Quando:** a pesquisa inteligente roda e o resultado chega. **Como:** Uma faixa de células cruza o campo da esquerda para a direita. Depois, a frente cobre com cinza os cartões que não combinam. Quando ela termina, a grade se rearruma de uma vez. **Onde:** Busca no modo inteligente e filtro por cor. **Onde não:** Busca por texto comum: ela responde a cada letra e não anima. Frente: 8 células. **Movimento reduzido:** o resultado aparece pronto.

**Desfiar.** Conteúdo: 25 batidas, mais 400 ms para fechar. **Curva:** arrancada para sair, mola para fechar. **Quando:** a pessoa exclui um item. **Como:** A foto some de baixo para cima, primeiro devagar e depois de uma vez. Uma em cada três células cai, ganhando velocidade, na cor principal da foto. Depois os vizinhos deslizam até fechar o espaço, passam um pouco do ponto e voltam. **Onde:** Cartão de item, linha de lista, Etiqueta removida, bloco do Weaver. **Onde não:** Exclusão de mais de 12 itens: todos somem de uma vez. Frente: 4 células. **Movimento reduzido:** o item some e o espaço fecha.

**Voo medido.** O da própria tarefa. **Curva:** freada a cada avanço. **Quando:** uma tarefa tem começo, meio e fim. **Como:** A barra tem 2 células de altura. Quando a tarefa avança, a ponta corre até o novo valor e freia, em 18 batidas. As 4 últimas células ficam desfeitas enquanto a tarefa anda. Em 100%, a ponta fecha. **Onde:** Progresso, Aviso, passos da geração no Starling. **Onde não:** Tarefa sem duração conhecida: use Respirar ou Murmúrio. Frente: 4 células. **Movimento reduzido:** a barra avança sem a ponta desfeita.

**Anoitecer.** Travessia: 36 batidas. **Curva:** curva S. **Quando:** o tema troca entre claro e escuro. **Como:** A cor nova sobe pelo painel. O chassi troca junto, e a cor do app fica só na placa da marca. Texto e cartões trocam de cor quando a frente passa por eles. Ao clarear, a frente desce. **Onde:** Painel, inspetor e diálogo, todos juntos. **Onde não:** Troca automática do sistema com a janela em segundo plano. Frente: 8 no desenho, 16 na janela real. **Movimento reduzido:** o tema troca de uma vez.

**Asa.** Resposta: 333 ms. **Curva:** mola curta. **Quando:** a barra lateral ou o inspetor recolhe. **Como:** A borda do painel desliza de forma contínua, sem células. Os cartões se alargam junto com ela, na mesma curva. O painel passa só um pouco do ponto e volta, sem encostar na borda da janela. **Onde:** Janela: barra lateral e inspetor. **Onde não:** Mudança de tamanho da janela com o mouse: a borda segue a mão. Não usa frente. **Movimento reduzido:** o painel muda de largura de uma vez.

**Tecer.** Conteúdo: 25 batidas, mais 200 ms para o texto. **Curva:** freada. **Quando:** um bloco novo entra na página. **Como:** Fios horizontais entram pelos dois lados, um sim, um não. Os fios verticais cruzam por cima, em um segundo amarelo. A trama vira o fundo liso do bloco e o texto entra suave. **Onde:** Weaver: bloco novo, bloco solto na grade, troca do modo de página. **Onde não:** Texto sendo digitado e bloco que só muda de lugar. Frente: fios de 1 célula. **Movimento reduzido:** o bloco aparece pronto.

**Fio.** Conteúdo: 25 batidas. **Curva:** curva S. **Quando:** a pessoa liga duas notas. **Como:** Uma linha de 1 célula sai da primeira nota e chega à segunda. O próprio caminho é um S: sai reto, cruza e entra reto. A nota de destino acende quando a linha encosta. **Onde:** Weaver: ligação entre notas e mapa da grade. **Onde não:** Mapa com muitas ligações ao abrir: elas aparecem prontas. Não usa frente. **Movimento reduzido:** a linha aparece pronta.

**Arco.** Marca: 64 batidas. **Curva:** freada. **Quando:** o Finch abre. **Como:** As quatro cores da família sobem pela base do chassi, uma faixa por vez, e assentam devagar no lugar. Cada faixa entra na anterior por células. **Onde:** Finch: chassi da janela, uma vez por abertura. **Onde não:** Os outros três apps, o Finch no tema escuro e o Finch quando a janela só volta à frente. Frente: 6 células por faixa. **Movimento reduzido:** as faixas já aparecem no lugar.

**Abertura.** Marca: 64 batidas. **Curva:** curva S. **Quando:** o app abre pela primeira vez. **Como:** O pássaro do app surge a partir da cabeça, em preto e branco sobre a cor do app. A frase fica parada desde o começo. **Onde:** Primeira abertura e tela Sobre dos quatro apps. **Onde não:** Aberturas seguintes e telas de espera. Frente: 8 células. **Movimento reduzido:** o pássaro aparece pronto.

### Gesto: irradiar

As células partem de um ponto. Use quando a pessoa tocou em um lugar preciso.

**Bicada.** Aviso: 14 batidas. **Curva:** freada. **Quando:** a pessoa clica. **Como:** Um anel de 4 células sai do ponto tocado e some na borda. O comando roda no primeiro quadro, sem esperar o anel. **Onde:** Botão, Botão de ícone, Item de menu, Etiqueta, Amostra de cor. **Onde não:** Clique por teclado, que não tem ponto de toque, e clique para posicionar o cursor no texto. Frente: 4 células. **Movimento reduzido:** nada além da cor de pressionado.

**Desdobrar.** Troca: 14 batidas para abrir. Resposta: 10 batidas para o menu fechar. **Curva:** freada nos dois. **Quando:** um menu ou lista abre, e quando o menu fecha. **Como:** A superfície se fecha a partir do botão que a chamou. Quando o fundo de uma linha está quase completo, o ícone e o texto dela ganham opacidade e sobem 4 px, em 200 ms. A segunda linha começa 67 ms depois. A sombra cresce junto. O menu fecha no caminho inverso [ph]: já no primeiro quadro ele se desfaz em células, do lado mais longe até o ponto de onde nasceu. A célula que some leva junto o pedaço de fundo, borda, sombra, texto e ícone que está nela, e por isso nada fica solto nem sobra caixa vazia. Só a imagem demora: a ação roda, o foco volta e o clique passa para o que está embaixo no mesmo instante. O submenu aberto some na mesma onda. Seletor, Diálogo e Dica ainda somem de uma vez. **Onde:** Menu, Superfície flutuante, lista do Seletor, Diálogo e Dica. **Onde não:** Submenu: abre pronto, para não atrasar o caminho do mouse. Frente: 8 células. **Movimento reduzido:** a superfície aparece pronta e some de uma vez.

**Brilho.** Conteúdo: 25 batidas. **Curva:** freada. **Quando:** a pessoa marca um favorito. **Como:** A estrela fica cheia na quarta batida. Quatro raios brancos e quatro pontos na cor do app saltam, freiam e perdem células até sumir. **Onde:** Magpie: estrela do cartão e do inspetor. Só ao marcar. **Onde não:** Desmarcar favorito, marcar vários de uma vez e dar nota. Não usa frente. **Movimento reduzido:** a estrela troca para cheia.

**Eco.** Conteúdo: 25 batidas. **Curva:** freada. **Quando:** a pessoa copia uma cor ou um valor. **Como:** Dois contornos quadrados saem da amostra, na cor copiada, e perdem células enquanto freiam. A dica "Copiado" entra suave, em 200 ms, e fica 2 segundos. **Onde:** Amostra de cor, Paleta, Propriedade, código no Weaver. **Onde não:** Copiar arquivo ou imagem: ali o aviso escrito basta. Não usa frente. **Movimento reduzido:** só a dica "Copiado".

### Gesto: contornar

As células correm pela borda. Use para chamar atenção para a peça sem mexer no que há dentro.

**Pouso.** Troca: 14 batidas. **Curva:** freada. **Quando:** a pessoa escolhe um item. **Como:** A marca se fecha do centro para fora. Ao mesmo tempo, o anel de 2 px corre pelo contorno do cartão, a partir da marca. Ele já nasce com a espessura e os cantos redondos do final; só a ponta é quebrada em pedaços de 4 px. **Onde:** Cartão de item, Cartão de página, Marca de seleção. **Onde não:** Selecionar tudo ou arrastar uma área: as marcas aparecem de uma vez. Frente: 8 pedaços no anel, 4 células na marca. **Movimento reduzido:** anel e marca aparecem prontos.

**Alerta.** Aviso: 14 batidas. **Curva:** freada. **Quando:** o valor não serve. **Como:** O contorno de 2 px percorre a borda da esquerda para a direita. Ele já nasce com a espessura e os cantos redondos do final; só a ponta é quebrada em pedaços de 4 px. O ícone e a frase entram suaves, em 200 ms. O campo não treme. **Onde:** Campo, Campo numérico, Área de texto, Seletor. **Onde não:** Enquanto a pessoa ainda digita: valide ao sair do campo. Frente: 8 pedaços. **Movimento reduzido:** contorno e frase aparecem prontos.

**Ninho.** Aviso: 14 batidas. **Curva:** freada. **Quando:** um arquivo passa por cima da área. **Como:** A borda tracejada fecha, muda de cor e cresce até 6 células para dentro, mais densa por fora. Se o arquivo sai, ela volta na mesma ordem. **Onde:** Área de soltar, pasta da barra lateral, espaço vazio na grade do Weaver. **Onde não:** Arquivo que o app não abre: a borda não muda e o cursor avisa. Frente: 6 células. **Movimento reduzido:** a borda fica cheia, com 1 célula.

### Gesto: voar

As células saem do lugar e pousam em outro. Use quando algo vai de um ponto a outro.

**Migração.** Travessia: 36 batidas. **Curva:** curva S. **Quando:** um item vai para uma pasta. **Como:** O cartão se desfaz em até 60 células, em três cores tiradas da foto. Elas levantam devagar, cruzam rápido em arco e pousam devagar na pasta. A pasta acende quando as últimas chegam, e só então a contagem muda. **Onde:** Mover para pasta, guardar pelo Firefox, enviar um arquivo do Starling ao Magpie. **Onde não:** Arrastar com a mão até a pasta: a pessoa já fez o caminho. Use só o acender da pasta. Não usa frente. **Movimento reduzido:** a contagem muda e a pasta acende.

**Revoada.** Travessia: 36 batidas. **Curva:** curva S. **Quando:** um app chama o outro. **Como:** As 17 células do glifo levantam voo, giram e pousam como o glifo do outro app. A cor do chassi troca a partir do glifo, e o nome troca de forma suave: um sai no começo e o outro entra no fim. No tema escuro, só a placa da marca troca de cor. Se o novo glifo tem menos células, as que sobram pousam sobre outra. **Onde:** Botões "Enviar para" e cartões de resultado do Finch. **Onde não:** Troca de app feita pelo macOS. Frente: 8 células. **Movimento reduzido:** cor, glifo e nome trocam de uma vez.

**Murmúrio.** Espera: volta de 84 batidas, mais 25 no fim. **Curva:** S contínua, freada no fim. **Quando:** o Starling gera uma imagem. **Como:** Um bando de 150 células voa em conjunto, como os estorninhos no fim da tarde. Ele acelera e desacelera duas vezes por volta, sem parar. Quando a imagem fica pronta, o bando se abre e ela aparece do centro para fora. **Onde:** Starling: lugar da imagem em geração. Um bando por vez; as outras variações usam Respirar. **Onde não:** Listas, fundo de tela e espera de menos de 1 segundo. Frente: 8 células, no fim. **Movimento reduzido:** cartão liso com "Passo 9 de 12".

### Gesto: andar

A peça inteira muda de lugar ou de tamanho, sem células e sem batidas. Ela anda de forma contínua, passa um pouco do ponto e volta.

**Salto.** Troca: 467 ms. **Curva:** freada na frente, mola atrás. **Quando:** a pessoa troca a opção ativa. **Como:** O lado da frente da marca corre e freia no lugar. O lado de trás sai 67 ms depois, passa um pouco do ponto e volta. A marca se estica no caminho e se encolhe um instante ao chegar, sem sair da trilha. **Onde:** Segmentado, Aba, modo de página do Weaver. **Onde não:** Item de navegação da barra lateral: ali o fundo troca de uma vez. Não usa frente. **Movimento reduzido:** a marca aparece na nova opção.

**Ramo.** Troca: 467 ms. **Curva:** mola. **Quando:** a pessoa abre uma pasta na barra lateral. **Como:** As linhas de baixo descem de forma contínua, passam um pouco do ponto e voltam. Cada pasta filha entra suave quando há espaço para ela. Para fechar, o caminho é o inverso. **Onde:** Pasta com subpastas, seção do inspetor, grupo recolhível do Weaver. **Onde não:** Lista com mais de 12 filhos: abre de uma vez. Não usa frente. **Movimento reduzido:** a pasta abre pronta.

**Formação.** Deslize: 400 ms por cartão, 633 ms no total. **Curva:** mola. **Quando:** a pessoa troca de mosaico para lista. **Como:** Cada cartão desliza e muda de tamanho até a nova posição, passa um pouco do ponto e volta. Ele sai 33 ms depois do anterior. O texto da linha entra suave quando o cartão chega. Só os visíveis andam. **Onde:** Troca de visualização, mudança de ordem, resultado da busca. **Onde não:** Mudança de largura da janela e rolagem. Não usa frente. **Movimento reduzido:** a nova grade aparece pronta.

**Mergulho.** Deslize: 400 ms. **Curva:** mola. **Quando:** a pessoa abre um item. **Como:** A foto cresce do lugar dela até um pouco além do tamanho final e volta. Posição, largura, altura e raio mudam juntos, de forma contínua. Para fechar, ela volta ao cartão de origem. **Onde:** Cartão de item, prévia rápida com a barra de espaço, capa no Weaver. **Onde não:** Item aberto a partir de outro app: ele já aparece grande. Não usa frente. **Movimento reduzido:** a foto aparece grande.

**Bando.** Deslize: 400 ms por cartão, 533 ms no total. **Curva:** mola. **Quando:** a pessoa arrasta vários itens juntos. **Como:** Os cartões correm até o cursor, passam um pouco do ponto e voltam, empilhados com 8 px de diferença. Cada um sai 33 ms depois do anterior. A contagem entra suave no fim. Com mais de 3 itens, só 3 cartões aparecem na pilha. **Onde:** Seleção múltipla no Magpie, blocos no Weaver. **Onde não:** Arrastar um item só: ele acompanha a mão, sem pilha. Não usa frente. **Movimento reduzido:** a pilha aparece pronta.

**Poleiro.** Resposta: 333 ms para entrar e 333 ms para sair. **Curva:** mola para entrar, arrancada para sair. **Quando:** um aviso aparece e vai embora. **Como:** Ele sobe da base do painel, passa um pouco do ponto e volta para o lugar. Depois do tempo de leitura, desce: começa devagar e termina rápido. **Onde:** Aviso. **Onde não:** Erro em campo, que usa Alerta, e pergunta que exige resposta, que usa Diálogo. Não usa frente. **Movimento reduzido:** o aviso aparece e some de uma vez.

**Ninhada.** Deslize: 400 ms por cartão, 500 ms no total. **Curva:** mola. **Quando:** uma imagem vira quatro variações. **Como:** As quatro saem do lugar da primeira, cada uma 33 ms depois da outra, passam um pouco do ponto e voltam para a grade. Assim a pessoa vê de onde elas vieram. **Onde:** Starling: variações e lote de imagens. **Onde não:** Imagens sem relação entre si: use Chegada. Não usa frente. **Movimento reduzido:** as quatro aparecem na grade.

### Gesto: repetir

O desenho volta ao começo. Use só enquanto o app espera ou ouve.

**Respirar.** Espera: volta de 84 batidas. **Curva:** curva S. **Quando:** o conteúdo ainda não chegou. **Como:** Uma faixa de 16 células passa por todos os cartões como se eles fossem uma peça só. Entra devagar, cruza rápido e sai devagar, como uma respiração. **Onde:** Cartão em espera, lista e inspetor vazios durante a carga. **Onde não:** Espera de menos de meio segundo: não mostre nada. Frente: 8 de cada lado. **Movimento reduzido:** cartão liso e parado.

**Canto.** Enquanto houver som. **Curva:** freada para subir, curva S para descer. **Quando:** há som tocando ou sendo gravado. **Como:** Cada barra tem 1 célula de largura. Ela sobe rápido com o som e desce devagar. A altura segue o volume e é arredondada para células inteiras. **Onde:** Prévia de áudio no Magpie, ditado no Finch e no Weaver. **Onde não:** Arquivo de áudio parado: mostre a onda fixa. Não usa frente. **Movimento reduzido:** onda fixa e o tempo em números.

**Trinado.** Espera: volta de 84 batidas. **Curva:** freada para subir, arrancada para cair. **Quando:** o Finch está pensando. **Como:** Três peças de 2 × 2 células, nas cores dos três apps que ele consulta, pulam uma depois da outra. Sobem rápido e freiam no alto; caem devagar e ganham velocidade. **Onde:** Finch: conversa, antes da primeira palavra da resposta. **Onde não:** Resposta que já começou: o próprio texto mostra o avanço. Não usa frente. **Movimento reduzido:** três peças paradas e "Pensando".

### Regras

- No máximo uma animação de área grande por vez. Em lista, só anime o que está visível; mais de 12 itens chegam juntos, sem fila.
- A duração não cresce com o tamanho da peça.
- Texto não se desfaz em células nem surge de uma vez. Ele ganha opacidade e sobe 4 px, em `tempo/texto`. A exceção é o menu que fecha: ali o texto sai com a célula em que está. Em movimento, só texto, ícone, dica e sombra podem usar opacidade. Parada, só a peça desativada usa, a 40%.
- Contorno que corre pela borda já nasce com a espessura e o canto redondo do final. Só a ponta é quebrada em pedaços de 4 px.
- Só a espera se repete. Ela para quando a janela perde o foco e, depois de 5 s, ganha um texto que diz o que está acontecendo ([WCAG 2.2.2](https://www.w3.org/WAI/WCAG21/Understanding/pause-stop-hide.html)).
- Nada pisca mais de três vezes por segundo ([WCAG 2.3.1](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)).
- Não anime rolagem, digitação, arrastar divisória nem mudança de tamanho da janela.
- Sem animação em curso, o app não pode pedir quadros novos.

## Components

Medidas em pontos. "Ids" são do Figma. Estados que não aparecem seguem esta tabela.

| Estado | Regra comum |
|---|---|
| hover | um tom acima do fundo, com Varredura em botões |
| pressionado | igual ao hover, com Bicada |
| foco | efeito `foco`; no chassi, contorno interno |
| ativo | fundo próprio e peso 600; ícone cheio, se existir |
| desativado | peça inteira a 40%, sem hover e fora do Tab; a dica diz por quê |
| carregando | a peça mantém o tamanho; o texto vira verbo em andamento, "Importando" |

### Ação

**Botão** `2:98`. Altura 28 ou 36, raio 8, respiro 8 à esquerda e 12 à direita com ícone; 12 dos dois lados sem ícone. Ícone 20, espaço 4, texto `rotulo/m`.

| Tipo | Fundo | Hover | Texto | Uso |
|---|---|---|---|---|
| primário | `app/acento` | `app/acento-hover` | `app/sobre-acento` | a ação principal, uma por painel |
| secundário | `fundo/controle` | `fundo/controle-hover` | `texto/forte` | as outras |
| fantasma | nenhum | `fundo/controle` | `texto/forte` | ação de baixo peso, dentro de lista ou barra |

- Faça: verbo no texto, "Criar pasta". Não faça: "OK", "Sim", dois primários lado a lado ou botão só com cor de erro.

**Botão de ícone** `2:117`. 28 × 28, raio 8, ícone 20. `Onde` é painel, chassi ou placa. Ativo: `acento/suave` no painel, `chassi/ativo` no chassi. Sempre tem dica e nome acessível.

**Menu** `4:294` e **Superfície flutuante** `22:237`. Raio 12, respiro 4, `fundo/flutuante`, efeito `flutua`. Largura de 180 a 320. Abre 4 abaixo do botão e vira para cima se não couber. Mais de 9 itens pedem grupos.

**Item de menu** `4:255`. Altura 28, raio 8, respiro 4 e 8. Ícone, texto `corpo/m`, atalho em `rotulo/p` `texto/fraco`. O item que apaga usa `sinal/erro` e fica por último, depois de um divisor.

**Título de grupo** `22:234`. Altura 28, `rotulo/p`. Três lugares: painel, menu e chassi. **Divisor** `22:235`. Linha de 1 em `borda/sutil`, com 4 acima e abaixo. Prefira espaço a divisor.

### Entrada

**Busca** `2:158`. Altura 28, largura de 240 a 480. Um campo só para os dois modos. O botão "Inteligente", de 20, liga a pesquisa por significado: o fundo vira `acento/suave`, o ícone vira `significado` e o botão fica com a cor do app. O modo fica como a pessoa deixou. A busca por texto responde a cada letra; a inteligente responde 300 ms depois da última.

**Campo** `2:126`, **Área de texto** `22:221`, **Campo numérico** `22:214`. Fundo `fundo/controle`, raio 8, respiro 8, `corpo/m`. Em repouso, sem contorno. No foco, fundo do painel e anel. No erro, contorno interno de 2 em `sinal/erro` e uma frase embaixo. O exemplo dentro do campo não substitui o rótulo. No numérico, a seta soma 1 e com Shift soma 10.

**Seletor** `2:139`. Como o campo, com a seta `baixo` à direita. A lista é uma superfície flutuante com a largura do seletor. Com até 3 opções curtas, prefira o segmentado.

**Segmentado** `2:229`. Altura 28, raio 8, respiro 4; opção de 28 × 20, raio 4. A ativa tem `fundo/painel` e ícone em `acento/texto`. De 2 a 5 opções, todas visíveis.

**Interruptor** `2:234`. 36 × 20, raio 8, respiro 4, chave de 12 com raio 4. Desligado `borda/forte`, ligado `app/acento`. Vale na hora. Se a mudança só vale depois de confirmar, use a marca de seleção.

**Marca de seleção** `2:239`. 20 × 20, raio 4. Vazia: contorno de 1 em `borda/forte`. Marcada: `app/acento` com o glifo do app a 10. Parcial: traço de 10 × 2. O glifo substitui o visto em todos os apps.

**Deslizante** `4:355`. Trilho de 4, chave de 12 com raio 4. O lado cheio usa `acento/texto`. A dica mostra o valor durante o arraste.

**Linha de ajuste** `22:222`. Rótulo, ajuda opcional e interruptor. A linha toda é clicável.

### Navegação

**Janela** `22:309`. O esqueleto do capítulo "Layout", com três espaços para conteúdo.

**Item de navegação** `2:198`. 184 × 28, raio 8, respiro 4 e 8; nível 2 recua para 20. Sobre o chassi: texto em `chassi/texto`, contagem em `chassi/texto-medio`. Ativo: `chassi/ativo`, texto em `rotulo/m`, ícone em `acento/texto`. No máximo dois níveis na barra; o resto se abre no painel.

**Aba** `22:275`. Altura 28, raio 8, respiro 12, espaço 4 entre abas. A ativa tem `fundo/controle` e peso 600. Troca a visão do mesmo conteúdo, não o lugar.

**Trilha** `22:276`. Nível anterior em `texto/medio`, atual em `rotulo/m`. Acima de três níveis, os do meio viram reticências com menu.

**Barra de rolagem** `22:308`. Por cima do conteúdo, a 2 da borda. Largura 4, e 8 com o mouse. Some parada, salvo se o macOS estiver ajustado para sempre mostrar.

**Controles da janela** `4:359`. Só o lugar dos botões nativos.

**Placa da marca** `44:4633`. Fundo `app/acento` nos dois temas, texto e ícone em `app/sobre-acento`, raio 16. Na barra lateral, 184 × 80. No topo da janela estreita, altura 44. Dentro dela, o botão de ícone usa `Onde` placa.

### Conteúdo

**Cartão de item** `4:88`. Foto com raio 8, sem moldura e sem sombra. Legenda de 16, a 4 da foto: nome em `texto/forte` e formato em `texto/fraco`. Com o mouse, duas ações no canto superior direito. Selecionado: anel, marca de seleção no canto superior esquerdo e nome em `acento/texto`. Selo de duração ou 3D: `selo/fundo` com `selo/texto`, altura 20, raio 4.

**Cartão em espera** `22:302`. O tamanho do cartão final, em `fundo/controle`. O conteúdo não pode empurrar a tela ao chegar.

**Etiqueta** `2:167`. Altura 20, raio 4, respiro 8, `rotulo/p`. Normal, ativa (filtro ligado) e removível, com `icone-16/fechar`.

**Propriedade** `4:101`. Linha de 24: nome em `texto/fraco` à esquerda, valor em `texto/forte` à direita. Clicar no valor copia.

**Paleta** `4:98` e **Amostra de cor** `4:91`. Paleta: até 6 cores, da mais presente para a menos, altura 28, raio 8. Amostra: 20 × 20, raio 4. Cor quase preta ganha contorno de 1 em `borda/amostra`. Clicar copia o código da cor.

**Glifo** `1:312`. 20 × 20, em 5 × 5 células de 4. O desenho segue `app/glifo`: trocar o modo do app troca o glifo. Aparece na placa, na marca de seleção e no que leva a outro app. A moldura é também o ícone do aplicativo Magpie, e a trama, o do Weaver. O glifo não é a logo. [ph]

**Medidor** `4:138`. Cinco células de 12, raio 4, espaço 2. Serve para a nota e para a semelhança. Não mostre a semelhança em porcentagem, porque o número não tem sentido para a pessoa.

**Célula de tabela** `18:2509`. Só no Weaver. Cabeçalho 28, linha 36, divisor só embaixo. Texto à esquerda, número à direita.

### Retorno

**Aviso** `4:351`. Altura 44, raio 12, na base do painel, a 16 da borda. Um por vez. Tarefa longa mostra progresso. Aviso com "Desfazer" fica 10 s e não some com o mouse em cima.

**Progresso** `4:239`. 144 × 8: 36 células de 4 × 4 por fileira, em duas fileiras, coladas e sem raio. A parte cheia usa `acento/texto` e o resto usa `fundo/controle-hover`. As 4 últimas colunas cheias ficam desfeitas enquanto a tarefa anda e fecham em 100%. A largura cresce de 4 em 4. Sem total conhecido, use a contagem escrita, não uma barra que vai e volta.

**Dica** `4:296`. `fundo/inverso`, altura 28, raio 8. Aparece depois de 500 ms, ou na hora se outra acabou de fechar. Nome do controle e atalho, sem ponto final.

**Diálogo** `22:249`. Largura 440, raio 16, respiro 16, `fundo/flutuante` com contorno de 1 em `borda/sutil`, sobre `fundo/veu`. Título que é uma pergunta, uma frase, até dois botões de 36 com o principal à direita. O foco começa no primeiro campo. Quando a ação apaga, o foco começa em "Cancelar". Se a ação pode ser desfeita, não pergunte: faça e ofereça "Desfazer".

**Área de soltar** `22:291`. Raio 16. Em espera, borda de células de 4 em `borda/forte`. Com arquivo por cima, a borda cresce até 24 para dentro, 6 células, em `acento/texto`. Redesenhe a borda a cada tamanho, sem esticar.

**Vazio** `22:292`. Ícone a 40 em `texto/fraco`, título em `titulo/p`, uma frase e um botão. Diz o que falta e como começar.

### Quando falta uma peça

1. Tente compor com as que existem.
2. Se não der, crie com os tokens: escolha o raio pela função, a altura entre 20, 28 e 36, e o fundo entre os de `tema`.
3. Defina todos os estados da tabela comum, nos dois temas e nos quatro apps.
4. Coloque na biblioteca comum, nunca dentro de um app, e avise o ph.

## Icons

Vale a versão 1: 9 × 9 blocos, uma espessura só. [ph] As regras abaixo foram medidas nos ícones dela.

### Regras

1. Uma grade só: no máximo 9 × 9 blocos de 2 px, em caixa de 20 px. Nunca use meio bloco.
2. Uma espessura só: toda linha tem 1 bloco. Não existe linha fina por dentro. [ph]
3. Peso parecido: perto de 27 blocos cheios por ícone de contorno, entre 12 e 49. Os cheios ficam entre 33 e 64.
4. O canto redondo é um bloco a menos. Moldura perde 1 bloco em cada quina; círculo perde 2, em degrau.
5. Diagonal de contorno toca só pela quina. Sinal solto, como o X, a setinha e o certo, tem 2 blocos de largura em cada degrau.
6. Peça com menos de 4 blocos de lado é cheia, sem furo que feche em tamanho real.
7. Um detalhe só por dentro da moldura, no centro óptico, com pelo menos 1 bloco vazio em volta.
8. Objeto simétrico tem largura ímpar, para haver um bloco no eixo. Preencha 9 blocos na altura ou na largura, salvo sinais.
9. O que não cabe em 9 × 9 perde partes. Guarde a silhueta e o traço que identifica.
10. Tamanhos: 20 px e seus múltiplos inteiros, como 40. Em 16 px, use os componentes `icone-16/`.
11. O ícone tem uma cor só, herdada do texto (`currentColor` no SVG, variável `texto/forte` no Figma). Contraste mínimo de 3:1 com o fundo, salvo controle desativado. Sobre o amarelo do Weaver, use preto.
12. Contorno é o padrão. A versão `-cheio` indica item selecionado ou ligado, junto de outro sinal, como a cor de fundo.
13. A trama xadrez significa que o app usa inteligência: pesquisa por significado e pasta inteligente. Não tem outro uso.
14. Ícone sem rótulo só em ação frequente, sempre com dica ao passar o mouse e nome acessível. A área clicável tem no mínimo 24 × 24 px.

### O que não fazer

- Usar tamanho fora da lista, que dá bloco quebrado.
- Girar em ângulos que não sejam múltiplos de 90 graus, inclinar ou esticar.
- Aplicar raio, sombra, gradiente ou contorno extra ao ícone.
- Deixar mancha onde havia furo, ou duas linhas sem 1 bloco vazio entre elas.
- Redesenhar a pasta ou a moldura em cada variação: copie a peça fixa.
- Aprovar um ícone só ampliado. Confira em 20 px.
- Usar trama como enfeite, estado desativado ou carregamento.
- Usar o cheio só para dar destaque. Tocar, pausar, parar, citacao e acao são cheios por natureza.
- Usar o brilho (`acao`) sem rótulo, ou para a pesquisa inteligente.

### Peças fixas

Copiar exatamente. `.` é vazio e `#` é bloco.

```
moldura     círculo     página    pasta       pessoa      balão       janela
.#######.   ..#####..   .####..   .###.....   ...###...   .#######.   .#######.
#.......#   .#.....#.   #...##.   #...####.   ..#...#..   #.......#   #.#.#####
#.......#   #.......#   #...###   #.......#   ..#...#..   #.......#   #########
#.......#   #.......#   #.....#   #.......#   ..#...#..   #.......#   #.......#
#.......#   #.......#   #.....#   #.......#   ...###...   #.......#   #.......#
#.......#   #.......#   #.....#   #.......#   .........   .#..####.   #.......#
#.......#   #.......#   #.....#   .#######.   .#######.   .#.#.....   .#######.
#.......#   .#.....#.   #.....#               #.......#   .##......
.#######.   ..#####..   .#####.               #.......#
```

- **Seta:** haste de 1 bloco, ponta de 5 de largura em 2 fileiras: `..#..` / `.###.` / `#.#.#` / `..#..`. Ponta diagonal: canto em L com a haste em escada.
- **Seta ou sinal em moldura ou círculo:** no máximo 5 × 5, no centro.
- **Letra solta:** 5 × 9 (M e W com 7, I com 3). **Letra em círculo:** 3 × 5 (M, N, W com 5 × 5 se couber sem encostar).
- **Rosto:** círculo com olhos em x 3 e 5 (2 blocos de altura em y 2 e 3, ou 1 bloco), boca em y 5 e 6.
- **Selo de ação, embaixo à direita, separado por 1 bloco vazio do resto** (abre-se o contorno ali): mais `.#.` / `###` / `.#.`; menos `###`; X `#.#` / `.#.` / `#.#`.
- **Desligado (-off):** risco de 9 blocos em diagonal, do canto de cima à esquerda ao de baixo à direita, com os blocos vizinhos ao risco apagados. Ver `bell-off`.
- **Alinhamento:** régua de 9 blocos e barras cheias. Ver `align-end-horizontal`.
- **-solid e -glyph:** silhueta cheia; o detalhe interno vira vazio de 1 bloco. Se os dois derem o mesmo desenho, tudo bem.

### Nomes e usos

Nos componentes, o nome é `icone/<nome>`. Nos arquivos, é `<nome>.svg`.

**Buscar e organizar:** buscar (pesquisa por texto); significado (pesquisa por significado, achar parecidos); filtro; ordem (ordenar); biblioteca (tudo); entrada (itens a organizar); recente; etiqueta; duplicado (arquivos repetidos); pasta; pasta-inteligente; estrela (favorito); fixar.

**Tipos de arquivo:** imagem; video; audio; modelo-3d; fonte; nota; link; cor (cor ou paleta).

**Ver e navegar:** inicio; mosaico; grade; lista; barra (mostrar ou esconder a barra lateral); navegador (extensão do Firefox); baixo; cima; direita; esquerda; ver; ocultar; opcoes (mais ações).

**Agir:** mais (adicionar, aumentar); menos (diminuir); fechar; certo (confirmar); importar; exportar (enviar a outro app); abrir-fora (abrir em outro app ou janela); copiar; editar; lixeira; desfazer; refazer; atualizar; bloquear.

**Criar, no Starling:** acao (gerar); modelo (modelo de IA); semente (seed); ampliar; recortar; tocar; pausar; parar.

**Escrever, no Weaver:** titulo; linha (página em linhas); blocos (página em blocos); tarefa; tabela; citacao; codigo; arrastar (alça); agenda.

**Conversar, no Finch:** conversa; microfone; enviar; conectar (integração).

**Sistema:** configuracoes (tela de preferências); ajustes (controles do contexto atual); pessoa; sino (avisos); info; ajuda; aviso (atenção).

**Têm versão cheia (`-cheio`):** biblioteca, entrada, recente, etiqueta, pasta, lixeira, estrela, fixar, nota, inicio, sino, conversa.

**Componentes de 16 px já criados (`icone-16/`):** buscar, mais, fechar, certo, baixo, cima, direita, esquerda.

**Fora da lista:** a página "Regras · ícones" do Figma tem mais 705 ícones, com nome `biblioteca/<nome em inglês>`. Se existe um `icone/` com o mesmo sentido, use o `icone/`.

### Arquivos

- SVG e guia de desenho: `/mnt/project-files/icones-pixel/biblioteca-9x9/`.
- Os desenhos da biblioteca partem do Pixelarticons, de Gerrit Halfmann, licença MIT. Mantenha o aviso da licença junto dos arquivos.

### Em aberto

- [em aberto] Avaliação do ph sobre os 705 ícones extras.
- [em aberto] Reconhecimento: nenhum ícone foi testado com pessoas.

## Texto da interface

- Português do Brasil, com "você", sem gíria e sem emoji.
- Botão é verbo no infinitivo. Menu também. Título de lugar é substantivo.
- Erro diz o que aconteceu e o que fazer: "Este formato não abre aqui. Converta para PNG ou JPG."
- Nunca culpe a pessoa e nunca mostre código de erro sozinho.
- Número com separador brasileiro: 2.481 itens, 18,4 GB. Data curta: 17 dez. 2026.
- Diga onde o dado está quando houver dúvida: "Tudo neste Mac".

## O que muda em cada app

### Magpie

Tem as funções do Eagle em versão compacta, a extensão do Firefox e a pesquisa por significado com o EmbeddingGemma 2. [ph]

- Peça central: mosaico de cartões. Inspetor sempre ligado ao item.
- A pesquisa inteligente mostra a semelhança no medidor e diz em uma frase por que o item apareceu.
- O modelo lê texto, imagem, vídeo e áudio ([Google](https://ai.google.dev/gemma/docs/embeddinggemma/model_card_2)). Para achar modelos 3D, gere imagens deles e indexe as imagens.
- A extensão usa os mesmos componentes em uma janela de 320, com raio 16.

### Starling

- Peça central: a imagem gerada. O pedido fica na base do painel, em um bloco `fundo/recuo` de raio 12, com o botão "Gerar" e o ícone `acao`.
- O progresso conta passos, "Passo 9 de 12", e nunca só porcentagem.
- O que é gerado aparece no Magpie sem exportar. [ph]

### Weaver

Três modos de página, escolhidos pela pessoa: linha, blocos e grade. [ph] Peças próprias, na página "Peças · Weaver":

| Peça | Id | Regra |
|---|---|---|
| Modo da página | `18:670` | no centro da barra do painel, com ícone e rótulo |
| Bloco | `18:705` | a largura vem do recipiente e a altura vem do texto |
| Alça de bloco | `18:711` | só no bloco sob o mouse, à esquerda |
| Linha | `18:763` | número em margem de 40; só a linha do cursor mostra as marcas do Markdown |
| Cartão de modo | `18:2276` | um por modo, no painel que abre ao trocar; o ativo usa `app/acento` |
| Medidor de colunas | `18:2333` | de 2 a 12 colunas; clicar na célula marca a última |
| Seleção da grade | `18:2181` | 4 para fora do item, raio 12, com a medida em colunas × linhas |
| Mapa da grade | `18:2338` | página em miniatura; as células cheias são o item |
| Cartão de página | `18:2514` | `fundo/painel` sobre coluna `fundo/recuo`, sem sombra |
| Célula da grade | `67:30` | vazia, só o contorno; com o mouse, `acento/suave` e o ícone de mais |
| Bloco vazio | `67:43` | convite "Escreva ou digite /", que some na primeira tecla |
| Paleta de comandos | `67:154` | 320 de largura; lista de até 350, rolável; rodapé com as teclas |

- Texto da página em `corpo/g`. Trocar de modo não pode apagar nem reordenar conteúdo.
- No modo grade, clicar em uma célula vazia cria um bloco ali. Depois, a pessoa só redimensiona. [ph] O bloco nasce com 1 célula, escolhido e com o cursor de texto dentro. Clicar e puxar já desenha o tamanho. [proposta]
- Digitar / abre a Paleta de comandos, nos três modos. [ph] Ela abre só no começo da linha ou depois de um espaço, junto ao cursor, e filtra enquanto a pessoa escreve. Setas escolhem, Enter insere, Esc fecha e deixa a barra como texto. [proposta]
- A paleta nunca sai da janela: sem espaço embaixo, abre ao lado ou acima. [proposta]

### Finch

- Peça central: conversa. A fala da pessoa fica à direita, em `fundo/controle`, raio 12. A resposta não tem balão.
- O resultado de outro app vem em um cartão com o glifo e a cor daquele app, e abre nele.
- Antes de apagar, enviar ou gastar, o Finch pergunta. O cartão mostra o que será feito.

## Desempenho

Os apps são inteiramente em Rust e cada um deve ocupar menos de 100 MB. [ph] Falta definir se é disco, memória ou os dois.

- Desenhe só o que está visível. Listas e mosaicos são virtualizados.
- Miniaturas têm o tamanho em que aparecem. Não carregue a foto inteira para o cartão.
- Embuta só os pesos 400 e 600 da Sora, e os ícones em SVG.
- Não use efeito que dependa de shader próprio ou de desfoque. Tudo neste livro se faz com retângulos, cantos redondos, texto, sombra externa e imagem.

## Do's and Don'ts

| Faça | Não faça |
|---|---|
| Use `acento/texto` para texto colorido no painel | Texto em amarelo #FFC100 sobre branco |
| Troque cor por células | Dissolver, brilhar ou usar gradiente |
| Conte o raio de dentro para fora | Pôr raio 16 em um botão porque ele é grande |
| Deixe a foto sem moldura | Contornar ou sombrear o cartão |
| Escreva "Mover para a lixeira" | Escrever "Tem certeza?" |
| Mostre a mesma ação no menu e no teclado | Esconder ação só no hover |
| Mantenha o tamanho enquanto carrega | Girar um círculo no meio da tela |
| Use o glifo como marca de seleção | Usar o visto ou inventar outro símbolo |
| Deixe o painel neutro | Pintar o painel de azul-claro |
| Use a peça comum e mude o modo do app | Copiar a peça e ajustar no app |

## Lista de conferência

Responda "sim" a tudo antes de entregar uma tela.

1. Todas as cores, raios, espaços e tempos vêm de tokens?
2. Não há gradiente, desfoque nem célula em cor intermediária? A opacidade só aparece em texto, ícone, dica, sombra e peça desativada?
3. Os raios são 24, 16, 12, 8 ou 4, e as curvas vizinhas fecham a conta?
4. Há no máximo um botão primário por painel?
5. A tela funciona nos quatro apps, no claro e no escuro?
6. O texto tem 4,5:1 e as formas têm 3:1?
7. Dá para fazer tudo só com o teclado, e o foco aparece?
8. Todo ícone sem rótulo tem dica e nome acessível?
9. Existem os estados vazio, carregando, erro e desativado?
10. A tela funciona em 344, 560, 800, 1120 e 1440 de largura?
11. Com "Reduzir movimento", nada se move e nada se perde?
12. Parada, a tela não pede quadros novos?

## Onde estão as coisas

- Ao trocar o ícone de uma instância no Figma, a cor volta ao padrão. Religue a cor à variável do lugar: `chassi/texto` no chassi, `app/sobre-acento` na placa e no botão primário, `acento/texto` no ativo.
- Base da interface: arquivo no Figma. É o arquivo que vale para regras, componentes, ícones e movimentos. Páginas: Comece aqui, Regras · livro completo, Regras · resumo visual, Regras · movimento, Regras · ícones, Peças · todos os apps, Peças · Weaver.
- Telas do Magpie e do Weaver: arquivo no Figma. Use só as páginas que começam com "Telas". As páginas de regras e peças desse arquivo não recebem mais mudanças.
- `tokens.json`, ao lado deste arquivo, no formato [DTCG 2025.10](https://www.w3.org/community/reports/design-tokens/CG-FINAL-format-20251028/).
- Este arquivo segue o formato [DESIGN.md](https://github.com/google-labs-code/design.md), por isso alguns títulos estão em inglês.
