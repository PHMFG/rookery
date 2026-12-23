O que as linhas de comando dos apps têm em comum, e o programa `rookery`, que cuida da biblioteca.

# Montar uma CLI

Cada comando diz o nome, o que pede, um exemplo e a função que faz. A ajuda, a leitura das opções, o JSON e o código de saída saem prontos e iguais em todos os apps.

```no_run
use rookery_cli::{Comando, Falha, Pedido, Programa, Resposta};
use rookery_store::Leitor;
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
    let itens = Leitor::abrir(pedido.biblioteca()?)?.quantos()?;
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

| Comando | O que faz |
| :- | :- |
| `rookery check` | Diz se está tudo bem. Não muda nada e funciona com os apps abertos |
| `rookery status` | Onde está, o tamanho, a versão e quais apps conseguem abrir |
| `rookery repair` | Conserta o que a conferência achou, com uma cópia antes. O que não deu para ler vem em `skipped` |
| `rookery rebuild` | Refaz as miniaturas e o índice da pesquisa |
| `rookery backup <destino>` | Copia a biblioteca inteira |
| `rookery restore <cópia>` | Volta a uma cópia |
| `rookery diagnose` | Um texto para colar em uma issue, sem nada seu |
| `rookery sample <destino>` | Uma biblioteca de mentira, para testar |

O caminho é um só: `rookery check` diz o que achou, e cada problema já vem com o conserto sugerido.

`criar_amostra` é a função por trás de `rookery sample`, para usar em testes e medições.
