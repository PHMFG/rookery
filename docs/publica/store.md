Guarda os arquivos da biblioteca, lê o que já está nela e conta o que mudou.

Uma biblioteca é uma pasta:

| Nome | O que tem |
| :- | :- |
| `rookery.db` | Itens, conteúdos e mudanças |
| `miniaturas.db` | Miniaturas de 256 px. Se for apagado, dá para refazer |
| `originais/` | Os arquivos intactos, com a impressão digital no nome |
| `copias/` | O banco como era antes de cada atualização |

```no_run
use rookery_store::Biblioteca;

let mut biblioteca = Biblioteca::abrir("/caminho/da/biblioteca")?;
let guardado = biblioteca.guardar("gato.png".as_ref(), "galeria")?;
biblioteca.mandar_para_lixeira(guardado.item())?;
# Ok::<(), rookery_store::Erro>(())
```

`Biblioteca` grava. `Leitor` só lê, e cada linha de trabalho abre o seu. Vários programas podem usar a mesma pasta ao mesmo tempo.

Copiar e reduzir imagens é a parte demorada. Para guardar muitas, chame `Biblioteca::preparar` em várias linhas e passe o resultado para `registrar`, que grava tudo de uma vez.
