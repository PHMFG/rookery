O que as linhas de comando dos apps têm em comum, e o programa `rookery`, que cuida da biblioteca.

# Montar uma CLI

Cada comando diz o nome, o que pede, um exemplo e a função que faz. A ajuda, a leitura das opções, o JSON e o código de saída saem prontos e iguais em todos os apps.

```no_run
use rookery_cli::{Comando, Falha, Pedido, Programa, Resposta};
use rookery_store::Reader;
use serde_json::json;

const CONTAR: Comando = Comando {
    nome: "count",
    resumo: "Diz quantos itens há na biblioteca",
    argumentos: &[],
    opcoes: &[],
    exemplos: &["galeria count"],
    fazer: contar,
};

fn contar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let itens = Reader::open(pedido.biblioteca()?)?.total()?;
    Ok(Resposta::certa(json!({ "items": itens }), format!("{itens} itens")))
}

fn main() -> std::process::ExitCode {
    let programa = Programa {
        nome: "galeria",
        versao: env!("CARGO_PKG_VERSION"),
        resumo: "Mostra a biblioteca.",
        comandos: &[CONTAR],
    };
    programa.rodar(std::env::args().skip(1))
}
```

No comando, o `Pedido` já vem lido e conferido:

| Para ler | Função |
| :- | :- |
| O que veio depois do nome do comando | `argumento` |
| Uma opção sem valor, com valor ou com número | `tem`, `valor`, `numero` |
| Se é para gravar ou só simular, com `Opcao::SIMULAR` | `efeito` |
| A pasta da biblioteca | `biblioteca` |
| Um andamento que só aparece para uma pessoa, nunca no JSON | `progresso` |

`Resposta::certa` leva os dados e o texto, e `com_codigo` troca o código de saída, como em uma conferência que achou problemas. Para escrever o texto: `tabela`, `contar`, `escrever_numero` e `escrever_bytes`.

```
use rookery_cli::{contar, escrever_bytes, escrever_numero, tabela};

assert_eq!(contar(2, "item", "itens"), "2 itens");
assert_eq!(escrever_numero(100_000_u64), "100.000");
assert_eq!(escrever_bytes(1_500_000), "1,5 MB");
println!("{}", tabela(&[("Itens", escrever_numero(12_u64))]));
```

As respostas usam `serde_json::json!`. Ponha `serde_json = "1"` no `Cargo.toml`. Um `Error` da biblioteca vira `Falha` sozinho, com o `?`.

# Janela e terminal no mesmo programa

Aberto pelo Finder, um app não recebe argumentos. Sem eles, abra a janela. Com eles, responda no terminal:

```no_run
use std::process::ExitCode;

use rookery_cli::Programa;

fn comecar(programa: &Programa, abrir_a_janela: fn() -> ExitCode) -> ExitCode {
    let escritos: Vec<String> = std::env::args().skip(1).collect();
    if escritos.is_empty() {
        return abrir_a_janela();
    }
    programa.rodar(escritos)
}
```

# Procurar pelo terminal e saber o que está escolhido na janela

Este é `rookery-cli/examples/shelf.rs`. `search` entende a mesma linguagem do campo de busca e entrega o nome, as etiquetas, a nota e o caminho do arquivo original. `selected` diz o que a pessoa escolheu na janela, para um agente trabalhar em cima daquilo.

```no_run
use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argumento, Codigo, Comando, Falha, Pedido, Programa, Resposta, contar};
use rookery_search::parse;
use rookery_store::{Error, ItemDetails, ItemId, Library, Reader};
use serde_json::{Value, json};

const APP: &str = "estante";
const SELECAO: &str = "selecao";

const PROCURAR: Comando = Comando {
    nome: "search",
    resumo: "Procura por palavras e filtros",
    argumentos: &[Argumento {
        nome: "busca",
        obrigatorio: true,
        resumo: "Palavras e filtros, entre aspas",
    }],
    opcoes: &[],
    exemplos: &["estante search \"gato tipo:imagem\""],
    fazer: procurar,
};

const ESCOLHIDOS: Comando = Comando {
    nome: "selected",
    resumo: "Mostra o que está escolhido na janela do app",
    argumentos: &[],
    opcoes: &[],
    exemplos: &["estante selected --json"],
    fazer: mostrar_escolhidos,
};

fn procurar(pedido: &Pedido) -> Result<Resposta, Falha> {
    let escrito = pedido.argumento(0).unwrap_or_default();
    Ok(responder(&achados(&pedido.biblioteca()?, escrito)?))
}

fn mostrar_escolhidos(pedido: &Pedido) -> Result<Resposta, Falha> {
    Ok(responder(&escolhidos(&pedido.biblioteca()?)?))
}

pub fn achados(biblioteca: &Path, escrito: &str) -> Result<Vec<ItemDetails>, Falha> {
    let leitor = Reader::open(biblioteca)?;
    let escrito = parse(escrito, &leitor.folders()?)?;
    if let Some(aviso) = escrito.notices.first() {
        let mensagem = format!("não entendi {}", aviso.source);
        return Err(Falha::nova(Codigo::UsoErrado, mensagem, aviso.hint));
    }
    leitor
        .find(&escrito.with_words())?
        .into_iter()
        .map(|entrada| Ok(leitor.details(leitor.item_id(entrada.sequence)?)?))
        .collect()
}

pub fn lembrar_escolhidos(biblioteca: &mut Library, itens: &[ItemId]) -> Result<(), Error> {
    biblioteca.set_data(SELECAO, json!(itens).to_string().as_bytes())
}

pub fn escolhidos(biblioteca: &Path) -> Result<Vec<ItemDetails>, Falha> {
    let leitor = Reader::open(biblioteca)?;
    let guardados = leitor.data(APP, SELECAO)?.unwrap_or_default();
    let itens: Vec<ItemId> = serde_json::from_slice(&guardados).unwrap_or_default();
    itens
        .into_iter()
        .map(|item| leitor.details(item))
        .filter(|ficha| !matches!(ficha, Err(Error::ItemNotFound)))
        .map(|ficha| Ok(ficha?))
        .collect()
}

pub fn em_json(ficha: &ItemDetails) -> Value {
    json!({
        "id": ficha.id,
        "name": ficha.name,
        "tags": ficha.tags,
        "rating": ficha.rating.stars(),
        "path": ficha.original,
    })
}

fn responder(fichas: &[ItemDetails]) -> Resposta {
    let itens: Vec<Value> = fichas.iter().map(em_json).collect();
    let mut linhas = vec![contar(fichas.len(), "item", "itens")];
    linhas.extend(fichas.iter().map(|ficha| ficha.name.clone()));
    Resposta::certa(json!({ "items": itens }), linhas.join("\n"))
}

fn main() -> ExitCode {
    let programa = Programa {
        nome: APP,
        versao: env!("CARGO_PKG_VERSION"),
        resumo: "Procura na biblioteca.",
        comandos: &[PROCURAR, ESCOLHIDOS],
    };
    programa.rodar(std::env::args().skip(1))
}
```

O app da janela e a linha de comando usam o mesmo nome no `Author`: é ele que separa os dados de cada app. A janela chama `lembrar_escolhidos` quando a seleção muda. Espere meio segundo sem mudança antes de gravar, porque cada gravação acorda todos os programas que acompanham a biblioteca.

O caminho do original é só para ler. Quem quiser mudar o arquivo faz uma cópia, muda a cópia e chama `trocar_conteudo`.

# Regras iguais em todas

- O comando nunca para para fazer uma pergunta.
- `--json` responde sempre no mesmo formato, também quando dá errado.
- `--dry-run` mostra o que o comando faria e não grava nada.
- O resultado sai em stdout; o andamento e os erros, em stderr.
- A biblioteca vem de `--library`, depois de `ROOKERY_LIBRARY`, depois da última que um app abriu.

```json
{ "format": 1, "ok": true, "command": "count", "code": "ok", "data": { "items": 12 } }
```

```json
{
  "format": 1,
  "ok": false,
  "command": "count",
  "code": "library_not_found",
  "error": { "message": "não há biblioteca em /x", "next": "ligue o disco ou escolha a pasta nova" }
}
```

| Saída | `code` | Quando |
| :- | :- | :- |
| 0 | `ok` | Deu certo |
| 1 | `problems_found` | A conferência achou problemas |
| 2 | `usage` | Comando ou opção que não existe |
| 3 | `library_not_found` | Não há biblioteca nesse lugar |
| 4 | `library_in_use` | Outro programa está usando a biblioteca |
| 5 | `app_too_old` | A biblioteca é mais nova que este programa, ou ainda está em um formato antigo |
| 6 | `disk_full` | Falta espaço no disco |
| 7 | `file` | Um arquivo ou pasta não pôde ser usado |
| 8 | `database` | O banco da biblioteca falhou |
| 9 | `not_found` | O que foi pedido não existe |
| 10 | `conflict` | O pedido não combina com o que já está lá |

O número de `format` só muda em uma versão anunciada. Campos novos podem aparecer sem mudar o número.

# O programa `rookery`

Ele confere e conserta uma biblioteca, e não vem dentro dos apps. Para instalar, você precisa do [Rust](https://rustup.rs) e do Xcode:

```bash
rustup run --install 1.100.1 cargo install --locked --git https://github.com/PHMFG/rookery --tag v0.2.0 rookery-cli
```

O começo do comando baixa a versão certa do Rust, se faltar. Depois, com os apps fechados, veja o que o conserto faria antes de consertar. Sem `--library`, vale a última biblioteca que um app abriu:

```bash
rookery repair --library PASTA_DA_BIBLIOTECA --dry-run
```

```bash
rookery repair --library PASTA_DA_BIBLIOTECA
```

| Comando | O que faz |
| :- | :- |
| `rookery check` | Diz se está tudo bem. Não muda nada e funciona com os apps abertos |
| `rookery status` | Onde está, o tamanho, a versão e quais apps conseguem abrir |
| `rookery repair` | Conserta o que a conferência achou, com uma cópia antes. Se o banco foi trocado, `restored` diz por qual cópia. Se as miniaturas danificadas foram guardadas, `thumbnails_backup` diz onde. `orphan_thumbnails` diz onde ficaram as miniaturas de fotos sem original. O que não deu para ler vem em `skipped` |
| `rookery rebuild` | Refaz as miniaturas e o índice da pesquisa |
| `rookery backup <destino>` | Copia a biblioteca inteira |
| `rookery restore <cópia>` | Volta a uma cópia |
| `rookery diagnose` | Um texto para colar em uma issue, sem nada seu |
| `rookery sample <destino>` | Uma biblioteca de mentira, para testar |

O caminho é um só: `rookery check` diz o que achou, e cada problema já vem com o conserto sugerido.

`criar_amostra` é a função por trás de `rookery sample`, para usar em testes e medições.
