Cores, raios, espaços, tempos e estilos de texto da família by ph.

O Rookery traz só os neutros. A cor de cada app entra por uma `Marca`:

```
use rookery_tokens::{Marca, Modo, Tema};

let tema = Tema::novo(&Marca::NEUTRA, Modo::Claro);
assert!(tema.texto.forte.contraste(tema.fundo.painel) > 4.5);
```

Os valores vêm de `docs/tokens.json`, e um teste recusa qualquer diferença.

Cada app monta a própria `Marca`. O destaque é dito duas vezes, `acento_no_claro` e `acento_no_escuro`, para nunca sumir no painel. Quem tem uma cor só repete a mesma.

`Cor` nasce do código do livro de regras, com `hex`. `com_opacidade` serve para véus e estados, `rgba` entrega o número que a tela pede, e `contraste` mede a leitura de um texto sobre um fundo:

```
use rookery_tokens::Cor;

let azul = Cor::hex(0x3366ff);
assert_eq!(azul.com_opacidade(50).rgba(), 0x3366_ff80);
assert!(azul.contraste(Cor::hex(0xffffff)) > 4.5);
```

# Movimento

`tempo` tem as durações, `curva` tem as cinco curvas e `frente` diz quantas células tem a faixa em que duas cores se misturam: 4 na peça pequena, 8 no botão e no painel, 16 na janela inteira. Uma `tempo::BATIDA` dura 1/30 de segundo, e a célula em movimento tem `celula::MOVIMENTO` de lado. Quem faz a conta é o `rookery-ui`.
