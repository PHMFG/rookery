Cores, raios, espaços, tempos e estilos de texto da família by ph.

O Rookery traz só os neutros. A cor de cada app entra por uma `Brand`:

```
use rookery_tokens::{Brand, ColorMode, Theme};

let tema = Theme::new(&Brand::NEUTRAL, ColorMode::Light);
assert!(tema.text.strong.contrast(tema.background.panel) > 4.5);
```

Os valores vêm de `docs/tokens.json`, e um teste recusa qualquer diferença.

Cada app monta a própria `Brand`. O destaque é dito duas vezes, `accent_light` e `accent_dark`, para nunca sumir no painel. Quem tem uma cor só repete a mesma.

`Color` nasce do código do livro de regras, com `hex`. `with_opacity` serve para véus e estados, `rgba` entrega o número que a tela pede, e `contrast` mede a leitura de um texto sobre um fundo:

```
use rookery_tokens::Color;

let azul = Color::hex(0x3366ff);
assert_eq!(azul.with_opacity(50).rgba(), 0x3366_ff80);
assert!(azul.contrast(Color::hex(0xffffff)) > 4.5);
```

# Movimento

`duration` tem as durações, `curve` tem as cinco curvas e `front` diz quantas células tem a faixa em que duas cores se misturam: 4 na peça pequena, 8 no botão e no painel, 16 na janela inteira. Uma `duration::BATIDA` dura 1/30 de segundo, e a célula em movimento tem `cell::MOVIMENTO` de lado. Quem faz a conta é o `rookery-ui`.
