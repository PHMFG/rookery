Pesquisa por significado: "gatos" acha a foto de um gato que se chama `IMG_0042.png`.

São duas partes. O `Client` é leve e fica dentro do app. O programa `rookery-indexer` carrega o modelo, lê textos e imagens e responde. Ele abre no primeiro pedido, atende todos os apps da mesma biblioteca e fecha sozinho depois de dois minutos sem uso, devolvendo a memória.

```no_run
use rookery_indexer::{Client, Content, ItemKey, NewItem, Candidates};

let cliente = Client::new("/caminho/da/biblioteca", "/caminho/do/modelo");
let gato = ItemKey::from([1; 16]);
cliente.index(&[NewItem {
    item: gato,
    content: Content::Image("/caminho/do/gato.png".into()),
}])?;

for achado in cliente.search("gatos", 50, Candidates::All)? {
    println!("{} {}", achado.item, achado.similarity);
}
# Ok::<(), rookery_indexer::Error>(())
```

Todo pedido espera a resposta. Chame fora da linha que desenha a tela.

## No app

Use sem o padrão, para não trazer o modelo junto: `rookery-indexer = { …, default-features = false }`. O programa vai ao lado do executável do app. Se estiver em outro lugar, diga onde com `Client::with_program`.

| Quando | O que fazer |
| :- | :- |
| O app abre | `missing` diz quais itens ainda não têm vetor. Mande esses para `index` |
| Um item entra ou muda | `index`. A fila fica gravada e continua depois de uma queda |
| Um item sai | `forget` |
| Um item perde a nota e as etiquetas | `forget_description`. A imagem continua |
| A pessoa abre a pesquisa | `warm_up`, para o modelo já estar pronto na primeira frase |
| `Failure::ModelMissing` | Mostre só a pesquisa por texto e os filtros. A fila espera o modelo |
| Depois de instalar o modelo | `verify_model` compara a soma dos arquivos |

Quem usa a biblioteca do Rookery não precisa montar isso à mão: o `Client` já é um `SemanticIndex` do `rookery-search`, e `bring_up_to_date` cuida da tabela acima.

`status` conta os prontos e os que estão na fila, e lista os danificados com o motivo. Um arquivo danificado não prende os outros. Para tentar de novo, mande-o outra vez.

Um item pode ter uma imagem e um texto ao mesmo tempo. Cada um é uma leitura separada, e o item aparece uma vez, com a melhor das duas notas. Mandar de novo um conteúdo igual ao já lido não custa nada.

`Candidates::Only` procura só nos itens dados, para juntar a pesquisa com pastas e filtros. A semelhança vai até 1. Perto de zero quer dizer que não há nada em comum, e um bom resultado costuma passar de 0,14.

## Outras funções do `Client`

| Para | Função |
| :- | :- |
| O vetor de uma frase, de um arquivo novo ou de um item já lido | `phrase_vector`, `content_vector`, `stored_vector` |
| Os itens mais perto de um vetor | `nearest` |
| Mudar quanto tempo o programa fica aberto sem uso | `with_idle_timeout`, dois minutos sem dizer |
| Mudar quanto tempo um pedido pode demorar | `with_timeout`, trinta segundos sem dizer |

`ItemKey` são os 16 bytes do item, com `bytes` para ler de volta.

## Trocar o modelo

`run_program` é o programa inteiro: recebe a função que abre o modelo e devolve um `Embedder`. Ele chama o `Embedder` com `embed_phrase`, `embed_text` e `embed_image`. `Model::open` devolve o do EmbeddingGemma 2. Os testes usam um de mentira, que responde na hora. `DecodedImage::colors` entrega a imagem já reduzida, em vermelho, verde e azul.

## Limites

- Lê como imagem tudo o que o `rookery-preview` abre: foto, vídeo, modelo 3D, PDF e fonte. De GIF e vídeo, um quadro só.
- Com `Content::Document`, lê também o começo do texto de PDF, TXT e Markdown.
- De um texto, lê as primeiras 2.048 palavras do modelo, cerca de três páginas. Divida os maiores.
- Precisa de um Mac com Apple Silicon.

## Na pasta da biblioteca

| Nome | O que tem |
| :- | :- |
| `vetores.db` | Os vetores e a fila. Com o programa fechado, pode ser apagado: `missing` devolve tudo e dá para refazer |
| `indexador.trava` | Garante um programa só por biblioteca |
| `indexador.sock` | A ligação com os apps. Se o caminho for comprido demais ou o disco não aceitar, fica na pasta temporária |

## O modelo

EmbeddingGemma 2, do Google, em dois arquivos na mesma pasta: `model.safetensors` e `tokenizer.json`. Nada é baixado sozinho.

De cada vetor sai a parte que é comum a tudo, medida uma vez com frases, textos e imagens variados. Sem isso, um nome sem sentido como `arquivo_1` parecia combinar com qualquer busca, e um texto sempre passava na frente de uma foto. A média fica em `centers/centers.bin`. Para refazer com outro modelo: `cargo run --release -p rookery-indexer --example make_centers -- PASTA_DO_MODELO PASTA_DE_IMAGENS_VARIADAS`, que usa `Model::without_centers` e `Vector::unit`.

Cada vetor tem 768 números de um byte. Os 256 primeiros ficam na memória e escolhem 500 candidatos. Os 768 decidem a ordem.

Para medir no seu Mac: `cargo run --release -p rookery-indexer --example measure -- PASTA_DO_MODELO PASTA_DE_IMAGENS`, depois de `cargo build --release -p rookery-indexer`.
