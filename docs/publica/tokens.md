Cores, raios, espaços, tempos e estilos de texto da família by ph.

O Rookery traz só os neutros. A cor de cada app entra por uma `Marca`:

```
use rookery_tokens::{Marca, Modo, Tema};

let tema = Tema::novo(&Marca::NEUTRA, Modo::Claro);
assert!(tema.texto.forte.contraste(tema.fundo.painel) > 4.5);
```

Os valores vêm de `docs/tokens.json`, e um teste recusa qualquer diferença.
