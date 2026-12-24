<img src="docs/marca/capa.png" alt="rookery: Componentes e assets para apps em Rust" width="100%">

**O Rookery é a base em Rust dos apps by ph.** Ele guarda cada arquivo uma vez só, encontra depois e traz as peças da interface. É escrito uma vez, e o que melhora aqui melhora em todos os apps.

Rook é a gralha e também a torre do xadrez. Rookery é a colônia onde as gralhas fazem ninho juntas.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/biblioteca-escuro.svg"><img src="docs/marca/icones/biblioteca-claro.svg" width="20" height="20" alt=""></picture>&nbsp; O que ele faz

| Parte | O que faz |
| :- | :- |
| **Guarda** | O original nunca é alterado, o repetido não ocupa espaço de novo e tudo o que você faz pode ser desfeito |
| **Encontra** | Por texto, por filtros e por significado. Tudo no seu computador |
| **Desenha** | Botões, janelas e mosaico iguais em todos os apps. O Rookery dá a forma, e o app dá a cor |
| **Avisa** | O que um app grava aparece no outro, sem exportar nada |
| **Cuida** | Confere, conserta, copia e restaura a biblioteca com um comando |
| **Atualiza** | O app avisa, baixa, confere e troca pela versão nova com um botão |

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/blocos-escuro.svg"><img src="docs/marca/icones/blocos-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Os pacotes

| Pacote | O que faz |
| :- | :- |
| [`rookery`](docs/publica/rookery.md) | Reúne todos em uma dependência só, com cada parte ligada por nome |
| [`rookery-tokens`](docs/publica/tokens.md) | Cores, raios, espaços e tempos |
| [`rookery-ui`](docs/publica/ui.md) | As peças da interface e o mosaico |
| [`rookery-store`](docs/publica/store.md) | Guarda, organiza, desfaz, avisa, copia e conserta |
| [`rookery-preview`](docs/publica/preview.md) | Abre foto, vídeo, modelo 3D, PDF e fonte como imagem |
| [`rookery-macos`](docs/publica/macos.md) | O único pacote que chama o macOS direto |
| [`rookery-search`](docs/publica/search.md) | Entende a busca e junta palavras, filtros e significado |
| [`rookery-indexer`](docs/publica/indexer.md) | O programa à parte que lê o significado das imagens |
| [`rookery-update`](docs/publica/update.md) | A atualização com um botão |
| [`rookery-report`](docs/publica/report.md) | O relato de quedas, que fica no seu Mac |
| [`rookery-cli`](docs/publica/cli.md) | A linha de comando de manutenção e a base das outras |
| [`galeria`](docs/publica/galeria.md) | Um app mínimo, para ver as peças e medir memória |

A interface não conhece os dados, e os dados não conhecem a interface. Quem une os dois é o app.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/tarefa-escuro.svg"><img src="docs/marca/icones/tarefa-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Situação

A versão 0.2.0 está pronta para os apps usarem. Ela corrige falhas da 0.1.1 que podiam apagar miniaturas e cópias da biblioteca, acerta a cor das fotos do iPhone e traz anotações, busca por repetidos e imagem com zoom. O guia de [`rookery`](docs/publica/rookery.md) mostra como começar um, há [um app completo](docs/publica/exemplo.md) para partir dele, e [Testar a tela](docs/publica/testes.md) ensina a testar sem abrir janela.

Em um M5 Pro, com 100 mil itens, a janela abre com as miniaturas em menos de meio segundo e tudo se move a 120 quadros por segundo. Parada, ela usa perto de 80 MB; rolando, até 170 MB, e a maior parte é da placa de vídeo.

O que ainda falta:

- Prévia de WebM, MKV, FBX e GLB compactado. Esses arquivos entram na biblioteca e são achados pelo nome, sem imagem.
- A atualização com um app aprovado pela Apple. Até lá, ela foi testada com um servidor de mentira.
- A leitura das imagens leva perto de 0,4 segundo por foto, em segundo plano. Uma biblioteca de 100 mil fotos leva horas na primeira vez.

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

Para criar uma biblioteca de teste e conferir se está tudo bem com ela:

```bash
cargo run --release -p rookery-cli -- sample /tmp/biblioteca-de-teste
```

```bash
cargo run --release -p rookery-cli -- check --library /tmp/biblioteca-de-teste
```

Para medir memória e velocidade no seu Mac:

```bash
cargo xtask medir
```

Para montar o site da documentação, com `brew install mdbook` feito antes:

```bash
cargo xtask site
```

Ele sai em `target/site/livro/index.html`. O [`SKILL.md`](docs/ia/SKILL.md) ensina um agente de IA a montar um app com o Rookery, a partir dos mesmos guias.

O livro de regras da interface está em [docs/DESIGN.md](docs/DESIGN.md), e o motivo de cada pacote de fora, em [docs/DEPENDENCIAS.md](docs/DEPENDENCIAS.md).

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/cor-escuro.svg"><img src="docs/marca/icones/cor-claro.svg" width="20" height="20" alt=""></picture>&nbsp; A marca

A torre só existe em preto ou em branco. As cores são chapadas, sem gradiente, e uma cor vira outra em células quadradas.

<img src="docs/marca/paleta.png" alt="Preto #131313, branco #FFFFFF e cinza #EFEFEF" width="432">

Os apps feitos com ele levam o selo:

<img src="docs/marca/feito-com-rookery.svg" alt="feito com rookery" width="209">

## A família

<table><tr><td width="33%"><a href="https://github.com/PHMFG/rookery"><img src="docs/marca/capa.png" alt="rookery"></a><br>A base em Rust</td><td width="33%"><a href="https://github.com/PHMFG/magpie"><img src="docs/marca/familia/magpie.png" alt="magpie"></a><br>Guarda e acha as suas referências</td><td width="33%"><a href="https://github.com/PHMFG/weaver"><img src="docs/marca/familia/weaver.png" alt="weaver"></a><br>Notas que você tece do seu jeito</td></tr></table>

## Licença

O código pode ser usado com a licença [MIT](LICENSE-MIT) ou com a [Apache 2.0](LICENSE-APACHE), à sua escolha. O que você enviar para cá entra com as mesmas duas.

A marca não entra nas licenças: o nome by ph, os nomes e os símbolos dos apps, as aves e as capas continuam reservados.

Os ícones partem do [Pixelarticons](https://pixelarticons.com), de Gerrit Halfmann, licença MIT. A letra é a [Sora](https://github.com/sora-xor/sora-font), licença OFL. As fotos dos exemplos são do [iNaturalist](https://www.inaturalist.org), licença CC0. Os avisos e a origem de cada foto estão em [terceiros/](terceiros/).
