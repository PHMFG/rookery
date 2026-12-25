O que as linhas de comando dos apps têm em comum, e o programa `rookery`, que cuida da biblioteca.

# Montar uma CLI

Cada comando diz o nome, o que pede, um exemplo e a função que faz. A ajuda, a leitura das opções, o JSON e o código de saída saem prontos e iguais em todos os apps.

```no_run
use rookery_cli::{Subcommand, Failure, Invocation, Program, Reply};
use rookery_store::Reader;
use serde_json::json;

const CONTAR: Subcommand = Subcommand {
    name: "count",
    summary: "Diz quantos itens há na biblioteca",
    arguments: &[],
    options: &[],
    examples: &["galeria count"],
    run: contar,
};

fn contar(pedido: &Invocation) -> Result<Reply, Failure> {
    let itens = Reader::open(pedido.library()?)?.total()?;
    Ok(Reply::ok(json!({ "items": itens }), format!("{itens} itens")))
}

fn main() -> std::process::ExitCode {
    let programa = Program {
        name: "galeria",
        version: env!("CARGO_PKG_VERSION"),
        summary: "Mostra a biblioteca.",
        commands: &[CONTAR],
    };
    programa.run(std::env::args().skip(1))
}
```

No comando, o `Invocation` já vem lido e conferido:

| Para ler | Função |
| :- | :- |
| O que veio depois do nome do comando | `argument` |
| Uma opção sem valor, com valor ou com número | `has`, `value`, `number` |
| Se é para gravar ou só simular, com `CommandOption::DRY_RUN` | `effect` |
| A pasta da biblioteca | `library` |
| Um andamento que só aparece para uma pessoa, nunca no JSON | `progress` |

`Reply::ok` leva os dados e o texto, e `with_code` troca o código de saída, como em uma conferência que achou problemas. Para escrever o texto: `table`, `pluralize`, `format_number` e `format_bytes`.

```
use rookery_cli::{pluralize, format_bytes, format_number, table};

assert_eq!(pluralize(2, "item", "itens"), "2 itens");
assert_eq!(format_number(100_000_u64), "100.000");
assert_eq!(format_bytes(1_500_000), "1,5 MB");
println!("{}", table(&[("Itens", format_number(12_u64))]));
```

As respostas usam `serde_json::json!`. Ponha `serde_json = "1"` no `Cargo.toml`. Um `Error` da biblioteca vira `Failure` sozinho, com o `?`.

# Janela e terminal no mesmo programa

Aberto pelo Finder, um app não recebe argumentos. Sem eles, abra a janela. Com eles, responda no terminal:

```no_run
use std::process::ExitCode;

use rookery_cli::Program;

fn comecar(programa: &Program, abrir_a_janela: fn() -> ExitCode) -> ExitCode {
    let escritos: Vec<String> = std::env::args().skip(1).collect();
    if escritos.is_empty() {
        return abrir_a_janela();
    }
    programa.run(escritos)
}
```

# Procurar pelo terminal e saber o que está escolhido na janela

Este é `rookery-cli/examples/shelf.rs`. `search` entende a mesma linguagem do campo de busca e entrega o nome, as etiquetas, a nota e o caminho do arquivo original. `selected` diz o que a pessoa escolheu na janela, para um agente trabalhar em cima daquilo.

```no_run
use std::path::Path;
use std::process::ExitCode;

use rookery_cli::{Argument, Code, Failure, Invocation, Program, Reply, Subcommand, pluralize};
use rookery_search::parse;
use rookery_store::{Error, ItemDetails, ItemId, Library, Reader};
use serde_json::{Value, json};

const APP: &str = "estante";
const SELECTION: &str = "selecao";

const SEARCH: Subcommand = Subcommand {
    name: "search",
    summary: "Procura por palavras e filtros",
    arguments: &[Argument {
        name: "busca",
        required: true,
        summary: "Palavras e filtros, entre aspas",
    }],
    options: &[],
    examples: &["estante search \"gato tipo:imagem\""],
    run: run_search,
};

const SELECTED: Subcommand = Subcommand {
    name: "selected",
    summary: "Mostra o que está escolhido na janela do app",
    arguments: &[],
    options: &[],
    examples: &["estante selected --json"],
    run: run_selected,
};

fn run_search(invocation: &Invocation) -> Result<Reply, Failure> {
    let query = invocation.argument(0).unwrap_or_default();
    Ok(reply(&matches(&invocation.library()?, query)?))
}

fn run_selected(invocation: &Invocation) -> Result<Reply, Failure> {
    Ok(reply(&selected(&invocation.library()?)?))
}

pub fn matches(library: &Path, query: &str) -> Result<Vec<ItemDetails>, Failure> {
    let reader = Reader::open(library)?;
    let query = parse(query, &reader.folders()?)?;
    if let Some(warning) = query.notices.first() {
        let message = format!("não entendi {}", warning.source);
        return Err(Failure::new(Code::UsageError, message, warning.hint));
    }
    reader
        .find(&query.with_words())?
        .into_iter()
        .map(|entry| Ok(reader.details(reader.item_id(entry.sequence)?)?))
        .collect()
}

pub fn remember_selected(library: &mut Library, items: &[ItemId]) -> Result<(), Error> {
    library.set_data(SELECTION, json!(items).to_string().as_bytes())
}

pub fn selected(library: &Path) -> Result<Vec<ItemDetails>, Failure> {
    let reader = Reader::open(library)?;
    let added_items = reader.data(APP, SELECTION)?.unwrap_or_default();
    let items: Vec<ItemId> = serde_json::from_slice(&added_items).unwrap_or_default();
    items
        .into_iter()
        .map(|item| reader.details(item))
        .filter(|details| !matches!(details, Err(Error::ItemNotFound)))
        .map(|details| Ok(details?))
        .collect()
}

pub fn to_json(details: &ItemDetails) -> Value {
    json!({
        "id": details.id,
        "name": details.name,
        "tags": details.tags,
        "rating": details.rating.stars(),
        "path": details.original,
    })
}

fn reply(all_details: &[ItemDetails]) -> Reply {
    let items: Vec<Value> = all_details.iter().map(to_json).collect();
    let mut lines = vec![pluralize(all_details.len(), "item", "itens")];
    lines.extend(all_details.iter().map(|details| details.name.clone()));
    Reply::ok(json!({ "items": items }), lines.join("\n"))
}

fn main() -> ExitCode {
    let program = Program {
        name: APP,
        version: env!("CARGO_PKG_VERSION"),
        summary: "Procura na biblioteca.",
        commands: &[SEARCH, SELECTED],
    };
    program.run(std::env::args().skip(1))
}
```

O app da janela e a linha de comando usam o mesmo nome no `Author`: é ele que separa os dados de cada app. A janela chama `remember_selected` quando a seleção muda. Espere meio segundo sem mudança antes de gravar, porque cada gravação acorda todos os programas que acompanham a biblioteca.

O caminho do original é só para ler. Quem quiser mudar o arquivo faz uma cópia, muda a cópia e chama `replace_content`.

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

No código, `Code` traz as três colunas em `number`, `name` e `meaning`.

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

`create_sample` é a função por trás de `rookery sample`, para usar em testes e medições.
