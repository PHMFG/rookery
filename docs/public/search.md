Entende o que a pessoa escreve no campo de busca e junta palavras, filtros e significado.

```no_run
use rookery_search::parse;
use rookery_store::Reader;

# fn main() -> Result<(), rookery_store::Error> {
let leitor = Reader::open("/Users/voce/Biblioteca")?;
let escrito = parse("gato tipo:imagem -tag:rua cor:azul", &leitor.folders()?)?;
let achados = leitor.find(&escrito.with_words())?;
# Ok(())
# }
```

Palavras soltas procuram no nome, nas etiquetas, na nota e nas anotações. Acento e maiúscula não fazem diferença. Aspas procuram o trecho exato, e um `-` na frente tira o que combina.

| Filtro | Também aceita | O que faz |
| :- | :- | :- |
| `tipo:imagem` | `type:` | Imagem, vídeo, áudio, fonte, 3d, documento ou outro |
| `formato:png` | `format:`, `ext:` | A extensão do arquivo |
| `tag:rua` | `etiqueta:` | Uma etiqueta, com ou sem acento |
| `pasta:"Viagem/Itália"` | `folder:` | Uma pasta e as que estão dentro dela. A barra separa as pastas, ou faz parte do nome, se houver uma pasta assim |
| `cor:azul` | `color:` | Perto de uma cor, por nome ou por código, como `#3366ff` |
| `estrelas:4` | `avaliacao:`, `rating:`, `stars:` | Quatro estrelas ou mais |
| `maior:2mb`, `menor:500kb` | `larger:`, `smaller:` | Tamanho do arquivo |
| `desde:2026-12`, `até:ontem`, `dia:hoje` | `since:`, `until:`, `date:` | Quando entrou na biblioteca |
| `sem:etiqueta`, `sem:pasta` | `without:` | O que ainda não foi organizado |
| `em:lixeira` | `in:trash` | Procura na lixeira |

Um filtro com um valor que não existe entra em `ParsedSearch::notices`, com o que a pessoa escreveu e a `hint` do que escrever. Cada app decide se mostra a dica ou se recusa a busca. Algo que parece filtro e não é, como `12:30`, é procurado como texto.

`with_words` monta a consulta inteira. `filters_only` deixa as palavras de fora, para elas irem à pesquisa por significado.

# Procurar também pelo significado

```no_run
use rookery_search::{Unavailable, SemanticIndex, SearchMode, Search, parse, search, match_reason};
use rookery_store::{Reader, SortOrder};

fn procurar(leitor: &Reader, indice: &impl SemanticIndex) -> Result<(), Unavailable> {
    let escrito = parse("gato tag:rua", &leitor.folders()?)?;
    let pesquisa = Search {
        mode: SearchMode::Everything,
        sort: SortOrder::Newest,
        limit: 200,
        ..Search::default()
    };
    let resultado = search(leitor, indice, &escrito, &pesquisa)?;
    if let Some(falta) = resultado.semantic_unavailable {
        println!("{falta}");
    }
    for achado in &resultado.matches {
        let ficha = leitor.details(leitor.item_id(achado.entry.sequence)?)?;
        println!("{}: {:?}", ficha.name, match_reason(&ficha, &escrito));
    }
    Ok(())
}
```

| `SearchMode` | O que traz |
| :- | :- |
| `Text` | Só o que tem as palavras escritas |
| `Meaning` | Só o que se parece com a frase, do mais parecido ao menos |
| `Everything` | Primeiro o que tem as palavras, depois o que se parece |

Os filtros valem para os três. Sem o modelo instalado, a busca por palavras responde do mesmo jeito, e `semantic_unavailable` diz o que faltou.

O que fica abaixo de `similar` vai para `less_similar`, para o app esconder até a pessoa pedir. O que fica abaixo de `weak_similarity` não aparece.

Sem dizer, os limites são 0,14 e 0,08. Em uma prova com 27 itens e 17 frases em português, entre fotos, vídeo, modelos 3D e textos, 28 das 31 respostas certas vieram no topo. O corte de 0,14 trouxe 81% das certas e 0,7% das erradas; o de 0,08, 94% e 5,6%. É uma amostra pequena: ajuste com a sua biblioteca, usando `cargo run --release -p rookery-indexer --example search -- PASTA_DO_MODELO PASTA_DE_ARQUIVOS "frase"`.

`similar` acha o que se parece com um item, sem trazer o próprio. `match_reason` diz se o motivo foi o nome, uma etiqueta, a nota, uma anotação ou o conteúdo.

# Manter o índice em dia

`bring_up_to_date` manda ao índice o que falta ler. Na primeira vez, passe `None`. Depois, passe o número que ela devolveu, e só o que mudou é lido de novo.

Cada item pode ter duas leituras, e vale a que combinar melhor com a busca:

| Leitura | De onde vem | Quando é refeita |
| :- | :- | :- |
| A aparência | A foto, um quadro do vídeo, o modelo 3D desenhado, a primeira página do PDF | Quando o arquivo muda |
| A descrição | O nome, as etiquetas e a nota. De PDF, TXT e Markdown, também o começo do texto | Quando um deles muda, sem ler a imagem de novo |

Uma foto só ganha descrição quando tem etiqueta ou nota, porque um nome como `IMG_0042` não diz nada. As anotações presas à imagem não entram na descrição: só a busca por palavras as encontra.

```no_run
# use rookery_search::{Unavailable, SemanticIndex, bring_up_to_date};
# use rookery_store::Reader;
use std::time::Duration;

fn acompanhar(leitor: &Reader, indice: &impl SemanticIndex) -> Result<(), Unavailable> {
    let mut vigia = leitor.watcher()?;
    let mut visto = bring_up_to_date(leitor, indice, None)?;
    while vigia.wait(Duration::from_secs(60))? {
        visto = bring_up_to_date(leitor, indice, Some(visto))?;
    }
    Ok(())
}
```

`SemanticIndex` é o contrato com quem lê os significados: `search`, `similar`, `missing`, `store`, `forget` e `forget_description`. O `Client` do `rookery-indexer` cumpre esse contrato. Nos testes, use um índice de mentira.

```no_run
use rookery_indexer::Client;
use rookery_search::{Search, parse, search, bring_up_to_date};
use rookery_store::Reader;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let indice = Client::new("/caminho/da/biblioteca", "/caminho/do/modelo");
let leitor = Reader::open("/caminho/da/biblioteca")?;
bring_up_to_date(&leitor, &indice, None)?;
let achados = search(&leitor, &indice, &parse("gatos", &[])?, &Search::default())?;
# Ok(())
# }
```

Depois de uma restauração, `bring_up_to_date` confere a biblioteca inteira e lê o que mudou.
