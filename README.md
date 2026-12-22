<img src="docs/marca/capa.png" alt="rookery: Componentes e assets para apps em Rust" width="100%">

**O Rookery é a base em Rust dos apps by ph.** Ele guarda cada arquivo uma vez só, encontra depois e traz as peças da interface. É escrito uma vez, e o que melhora aqui melhora em todos os apps.

Rook é a gralha e também a torre do xadrez. Rookery é a colônia onde as gralhas fazem ninho juntas.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/biblioteca-escuro.svg"><img src="docs/marca/icones/biblioteca-claro.svg" width="20" height="20" alt=""></picture>&nbsp; O que ele faz

| Parte | O que faz |
| :- | :- |
| **Guarda** | O original nunca é alterado, o repetido não ocupa espaço de novo e cada item tem um código que nunca muda |
| **Encontra** | Por texto, por filtros e, em breve, por significado. Tudo no seu computador |
| **Desenha** | Botões, janelas e mosaico iguais em todos os apps. O Rookery dá a forma, e o app dá a cor |
| **Avisa** | O que um app grava aparece no outro, sem exportar nada |

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/blocos-escuro.svg"><img src="docs/marca/icones/blocos-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Os pacotes

| Pacote | O que faz |
| :- | :- |
| `rookery-tokens` | Cores, raios, espaços e tempos |
| `rookery-store` | Grava, organiza, avisa e cuida da lixeira |
| `rookery-ui` | As peças da interface e o mosaico |
| `galeria` | Um app mínimo, para ver as peças e medir memória |

A interface não conhece os dados, e os dados não conhecem a interface. Quem une os dois é o app.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/tarefa-escuro.svg"><img src="docs/marca/icones/tarefa-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Situação

Em construção, ainda sem versão publicada. As cores, a biblioteca de arquivos e o mosaico já funcionam. A pesquisa, o histórico e a atualização ainda não existem.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/codigo-escuro.svg"><img src="docs/marca/icones/codigo-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Rodar no seu Mac

Você precisa do [Rust](https://rustup.rs) e do Xcode. A versão certa do Rust é baixada sozinha.

```bash
git clone https://github.com/PHMFG/rookery
```

```bash
cd rookery && git config core.hooksPath .githooks && cargo xtask verificar
```

Para ver as peças com 100 mil imagens de teste:

```bash
cargo run --release -p galeria
```

Para medir memória e velocidade no seu Mac:

```bash
cargo xtask medir
```

O livro de regras da interface está em [docs/DESIGN.md](docs/DESIGN.md).

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/cor-escuro.svg"><img src="docs/marca/icones/cor-claro.svg" width="20" height="20" alt=""></picture>&nbsp; A marca

A torre só existe em preto ou em branco. As cores são chapadas, sem gradiente, e uma cor vira outra em células quadradas.

<img src="docs/marca/paleta.png" alt="Preto #131313, branco #FFFFFF e cinza #EFEFEF" width="432">

Os apps feitos com ele levam o selo:

<img src="docs/marca/feito-com-rookery.svg" alt="feito com rookery" width="209">

## A família

<table><tr><td width="33%"><a href="https://github.com/PHMFG/rookery"><img src="docs/marca/capa.png" alt="rookery"></a><br>A base em Rust</td><td width="33%"><a href="https://github.com/PHMFG/magpie"><img src="docs/marca/familia/magpie.png" alt="magpie"></a><br>Guarda e acha as suas referências</td><td width="33%"><a href="https://github.com/PHMFG/weaver"><img src="docs/marca/familia/weaver.png" alt="weaver"></a><br>Notas que você tece do seu jeito</td></tr></table>

## Licença

A licença ainda não foi escolhida. Por enquanto, você pode ler o código, mas não tem permissão para usar em outro projeto.

Os ícones partem do [Pixelarticons](https://pixelarticons.com), de Gerrit Halfmann, licença MIT. A letra é a [Sora](https://github.com/sora-xor/sora-font), licença OFL. Os avisos estão em [terceiros/](terceiros/).
