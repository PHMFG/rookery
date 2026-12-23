Entende o que a pessoa escreve no campo de busca e junta palavras, filtros e significado.

```no_run
use rookery_search::ler;
use rookery_store::Leitor;

# fn main() -> Result<(), rookery_store::Erro> {
let leitor = Leitor::abrir("/Users/voce/Biblioteca")?;
let escrito = ler("gato tipo:imagem -tag:rua cor:azul", &leitor.pastas()?)?;
let achados = leitor.procurar(&escrito.com_palavras())?;
# Ok(())
# }
```

Palavras soltas procuram no nome, nas etiquetas e na nota. Acento e maiúscula não fazem diferença. Aspas procuram o trecho exato, e um `-` na frente tira o que combina.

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

Um filtro com um valor que não existe vira um aviso com a dica do que escrever. Cada app decide se mostra a dica ou se recusa a busca. Algo que parece filtro e não é, como `12:30`, é procurado como texto.

`com_palavras` monta a consulta inteira. `so_filtros` deixa as palavras de fora, para elas irem à pesquisa por significado.

# Procurar também pelo significado

```no_run
use rookery_search::{Falta, Indice, Modo, Pesquisa, ler, pesquisar, porque};
use rookery_store::{Leitor, Ordenacao};

fn procurar(leitor: &Leitor, indice: &impl Indice) -> Result<(), Falta> {
    let escrito = ler("gato tag:rua", &leitor.pastas()?)?;
    let pesquisa = Pesquisa {
        modo: Modo::Tudo,
        ordenacao: Ordenacao::MaisNovos,
        quantos: 200,
        ..Pesquisa::default()
    };
    let resultado = pesquisar(leitor, indice, &escrito, &pesquisa)?;
    if let Some(falta) = resultado.sem_significado {
        println!("{falta}");
    }
    for achado in &resultado.achados {
        let ficha = leitor.ficha(leitor.identificador(achado.entrada.ordem)?)?;
        println!("{}: {:?}", ficha.nome, porque(&ficha, &escrito));
    }
    Ok(())
}
```

| `Modo` | O que traz |
| :- | :- |
| `Texto` | Só o que tem as palavras escritas |
| `Significado` | Só o que se parece com a frase, do mais parecido ao menos |
| `Tudo` | Primeiro o que tem as palavras, depois o que se parece |

Os filtros valem para os três. Sem o modelo instalado, a busca por palavras responde do mesmo jeito, e `sem_significado` diz o que faltou.

O que fica abaixo de `parecido` vai para `menos_parecidos`, para o app esconder até a pessoa pedir. O que fica abaixo de `pouco_parecido` não aparece.

Sem dizer, os limites são 0,65 e 0,6. Eles saíram de uma medida pequena, com 14 itens e 26 frases em português: o que combinava com a frase ficou entre 0,60 e 0,83, e o que não combinava ficou quase sempre abaixo de 0,62 nas imagens e de 0,65 nos textos. As duas faixas se encostam, então uma busca pelo que não existe ainda pode trazer algo em `menos_parecidos`.

`parecidos` acha o que se parece com um item, sem trazer o próprio. `porque` diz se o motivo foi o nome, uma etiqueta, a nota ou o conteúdo.

# Manter o índice em dia

`por_em_dia` manda ao índice o que falta ler. Na primeira vez, passe `None`. Depois, passe o número que ela devolveu, e só o que mudou é lido de novo. Renomear uma foto não faz a foto ser lida outra vez.

```no_run
# use rookery_search::{Falta, Indice, por_em_dia};
# use rookery_store::Leitor;
use std::time::Duration;

fn acompanhar(leitor: &Leitor, indice: &impl Indice) -> Result<(), Falta> {
    let mut vigia = leitor.vigia()?;
    let mut visto = por_em_dia(leitor, indice, None)?;
    while vigia.esperar(Duration::from_secs(60))? {
        visto = por_em_dia(leitor, indice, Some(visto))?;
    }
    Ok(())
}
```

`Indice` é o contrato com quem lê os significados: `procurar`, `parecidos`, `faltam`, `guardar` e `esquecer`. O `Cliente` do `rookery-indexer` cumpre esse contrato. Nos testes, use um índice de mentira.

```no_run
use rookery_indexer::Cliente;
use rookery_search::{Pesquisa, ler, pesquisar, por_em_dia};
use rookery_store::Leitor;

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let indice = Cliente::novo("/caminho/da/biblioteca", "/caminho/do/modelo");
let leitor = Leitor::abrir("/caminho/da/biblioteca")?;
por_em_dia(&leitor, &indice, None)?;
let achados = pesquisar(&leitor, &indice, &ler("gatos", &[])?, &Pesquisa::default())?;
# Ok(())
# }
```

Depois de uma restauração, `por_em_dia` confere a biblioteca inteira e lê o que mudou.
