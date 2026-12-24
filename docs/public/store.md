Guarda os arquivos da biblioteca, organiza, procura, desfaz, copia, confere e conserta.

Uma biblioteca é uma pasta:

| Nome | O que tem |
| :- | :- |
| `rookery.db` | Itens, pastas, etiquetas, versões, histórico e dados de cada app |
| `miniaturas.db` | Miniaturas de 256 px e a assinatura visual de cada uma. Se for apagado, dá para refazer |
| `originals/` | Os arquivos intactos, só para leitura, com a impressão digital no nome |
| `apps/` | Uma pasta para cada app guardar o que é só dele |
| `copias/` | O banco de cada um dos últimos sete dias e de antes de cada mudança grande. Também guarda um original que apareceu alterado |

`Library` grava. `Reader` só lê, e cada linha de trabalho abre o seu. Quem precisa entregar um a várias linhas, como o `TileSource` do mosaico, põe o `Reader` em um `Mutex`. Vários programas podem usar a mesma pasta ao mesmo tempo.

# Abrir

`open` nunca cria uma biblioteca nova: se a pasta foi movida ou o disco saiu, responde `Error::LibraryNotFound`, e o app pede o novo caminho. `open_or_create` é para a primeira vez, e recusa uma pasta que já tem outros arquivos. Se o banco sumiu ou está vazio e a biblioteca já foi usada, a resposta das duas é `Error::LostDatabase`, e nada é escrito: abrir assim começaria uma biblioteca nova por cima da antiga. Basta um sinal de uso, como um original, uma cópia, a pasta de um app ou as miniaturas. Mostre o erro e deixe a pessoa decidir pelo `rookery repair`, que volta à melhor cópia. O `path` de `LostDatabase` é o do arquivo `rookery.db`, e não o da pasta.

Quem recebe esse conselho precisa do programa `rookery`, que não vem com o app. O guia da linha de comando mostra como instalar. Se as pessoas do seu app não usam o terminal, ofereça o conserto na tela, com `repair`.

Uma biblioteca de um formato antigo é atualizada ao abrir, com uma cópia do banco antes. Essa cópia nunca é apagada nem trocada por outra. Com `Author::maintenance`, ela não é atualizada, e a resposta é `Error::OutdatedFormat`.

`UserSettings::remember` anota onde a biblioteca está, para as linhas de comando e os outros apps a acharem sem perguntar. `UserSettings::library` lê essa anotação. Ela fica em `~/Library/Application Support/Rookery`, a mesma para todos os apps. Nos testes, use `UserSettings::at` com uma pasta provisória.

Abra com o caminho inteiro. Com um caminho relativo, como `./library`, os caminhos dos originais também saem relativos. `std::path::absolute` resolve.

O `Author` diz qual app está mexendo e por onde, pela tela ou pelo terminal. Ele aparece no histórico.

```no_run
use rookery_store::{UserSettings, Author, Library};

let autor = Author::screen("galeria");
let biblioteca = Library::open_or_create("/caminho/da/biblioteca", autor)?;
if let Some(ajustes) = UserSettings::for_user() {
    ajustes.remember(biblioteca.id(), biblioteca.folder())?;
}
# Ok::<(), rookery_store::Error>(())
```

# Guardar

```no_run
# use rookery_store::{Author, Library, Error};
# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
let guardado = biblioteca.add("gato.png".as_ref())?;
let caminho = biblioteca.original_path(guardado.item())?;
# Ok::<(), Error>(())
```

`add` sempre cria um item, e `item()` é sempre o item novo:

| Resposta | O que aconteceu |
| :- | :- |
| `Added::New` | O conteúdo não estava na biblioteca |
| `Added::Duplicate` | O mesmo conteúdo já estava lá, mesmo que só na lixeira ou em uma versão antiga. O item novo tem nome, pastas e etiquetas próprios, usa o original que já existia, e o espaço não aumenta |

Use `Duplicate` para avisar a pessoa. O que fazer com os dois itens está em "Achar e juntar repetidos".

Copiar e reduzir imagens é a parte demorada. Para guardar muitas, chame `Library::prepare` em várias linhas e passe o resultado para `add_prepared`, que grava tudo de uma vez. A biblioteca já precisa existir: na primeira vez, chame `open_or_create` antes de `prepare`.

```no_run
# use rookery_store::{Author, Library, Error, PreparedFile};
# let pasta = "/caminho";
use std::path::PathBuf;

use rookery_store::in_parallel;

let fotos: Vec<PathBuf> = vec!["um.jpg".into(), "dois.jpg".into()];
let andamento = |feitas, total| println!("{feitas} de {total}");
let preparadas = in_parallel(&fotos, &andamento, |foto| {
    Library::prepare(pasta.as_ref(), foto)
});
let prontas: Vec<PreparedFile> = preparadas.into_iter().filter_map(Result::ok).collect();
let sem_imagem = prontas.iter().filter(|foto| !foto.has_thumbnail()).count();
let mut biblioteca = Library::open(pasta, Author::screen("galeria"))?;
biblioteca.add_prepared(&prontas)?;
# Ok::<(), Error>(())
```

`in_parallel` divide uma lista entre os núcleos do Mac e responde na mesma ordem. `has_thumbnail` diz se deu para desenhar uma prévia. Os tipos de arquivo que têm prévia estão no guia do `rookery-preview`.

Só dá para guardar um arquivo que está no disco. Para uma imagem colada ou baixada, grave em um arquivo provisório, com o nome que o item deve ter, e guarde esse arquivo.

O original nunca muda. Uma edição entra com `replace_content`, que guarda a versão anterior.

Guardar de novo um arquivo cujo original sumiu ou foi alterado repõe o original em todos os itens que o usam.

# Organizar e desfazer

```no_run
# use rookery_store::{Author, Rating, Library, Error};
# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
# let item = biblioteca.add("gato.png".as_ref())?.item();
let pasta = biblioteca.create_folder("Viagem", None)?;
biblioteca.add_to_folder(&[item], pasta)?;
biblioteca.add_tags(&[item], &["gato", "rua"])?;
biblioteca.set_rating(&[item], Rating::MAX)?;
biblioteca.undo()?;
biblioteca.redo()?;
# Ok::<(), Error>(())
```

| Assunto | Funções |
| :- | :- |
| Item | `rename`, `rename_many`, `set_note`, `set_rating`, `set_source_url` |
| Etiqueta | `add_tags`, `remove_tag`, `rename_tag`, que junta duas quando o nome novo já existe |
| Pasta | `create_folder`, `rename_folder`, `move_folder`, `delete_folder`, `restore_folder`, `add_to_folder`, `remove_from_folder` |
| Pesquisa salva | `save_query`, `delete_query` |

`Reader::folders` devolve todas as pastas em uma lista só. `parent` diz dentro de qual cada uma está, e `items`, quantos ela tem direto, sem contar a lixeira. Para mostrar o conteúdo de uma, procure com `Rule::Folder`, que traz também o que está nas pastas de dentro. Para o número ao lado do nome combinar com isso, use `count` com a mesma regra. A lista vem em ordem alfabética, e não de árvore. Duas pastas podem ter o mesmo nome: `create_folder` não junta. Os identificadores das pastas de um item ficam na `ItemDetails`, em `folders`.

Para trazer uma pasta do disco sem repetir a que já existe, procure antes com `find_folder`:

```
# use rookery_store::{Author, Library, Error, FolderId};
# let raiz = tempfile::tempdir().expect("a pasta temporária aceita escrita");
# let mut biblioteca = Library::open_or_create(raiz.path(), Author::screen("galeria"))?;
fn trazer(biblioteca: &mut Library, nome: &str) -> Result<FolderId, Error> {
    match biblioteca.reader()?.find_folder(nome, None)? {
        Some(pasta) => Ok(pasta),
        None => biblioteca.create_folder(nome, None),
    }
}

let do_finder = "Fe\u{301}rias  2026";
let primeira = trazer(&mut biblioteca, do_finder)?;
assert_eq!(trazer(&mut biblioteca, do_finder)?, primeira);
assert_eq!(biblioteca.reader()?.folders()?.len(), 1);
# Ok::<(), Error>(())
```

Não compare o nome do disco com o de `folders`: `create_folder` junta os espaços repetidos e grava cada acento em uma letra só, e o Finder pode separar os dois. `find_folder` usa a mesma regra. Acento e maiúscula contam: "Avó" não acha "Avô", nem "avó". O segundo valor diz dentro de qual pasta procurar, e `None` é fora de todas. Uma pasta apagada não aparece. Se houver duas iguais, vem a mais antiga. Procurar e criar são duas chamadas: se dois apps trouxerem a mesma pasta no mesmo instante, ainda podem nascer duas.

`delete_folder` leva junto as pastas de dentro, e nunca os itens: eles continuam na biblioteca e nas outras pastas em que estavam. `restore_folder` traz de volta a pasta, as que foram com ela e os itens de cada uma:

```
# use rookery_store::{Author, Library, Error};
# let raiz = tempfile::tempdir().expect("a pasta temporária aceita escrita");
# let foto = raiz.path().join("praia.txt");
# std::fs::write(&foto, "praia").expect("a pasta temporária aceita escrita");
# let mut biblioteca = Library::open_or_create(raiz.path().join("b"), Author::screen("galeria"))?;
# let item = biblioteca.add(&foto)?.item();
let viagem = biblioteca.create_folder("Viagem", None)?;
let praia = biblioteca.create_folder("Praia", Some(viagem))?;
biblioteca.add_to_folder(&[item], praia)?;

biblioteca.delete_folder(viagem)?;
let leitor = biblioteca.reader()?;
assert!(leitor.folders()?.is_empty());
assert_eq!(leitor.total()?, 1);

biblioteca.restore_folder(viagem)?;
assert_eq!(leitor.folders()?.len(), 2);
assert_eq!(leitor.details(item)?.folders, [praia]);
# Ok::<(), Error>(())
```

Etiquetas com maiúsculas diferentes são a mesma, e com acentos diferentes, não: "Rua" e "rua" se juntam, "avo" e "avó" não.

`Rating::new` aceita de 0 a 5, e `stars` devolve o número.

Para dar um nome a cada item, use `rename_many`. Se um nome estiver vazio ou um item não existir, nenhum muda:

```no_run
# use rookery_store::{Author, Library, Query, Error, OperationKind};
# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
# let itens = biblioteca.reader()?.item_ids(&Query::default())?;
let nomes: Vec<_> = itens
    .iter()
    .zip(1..)
    .map(|(item, numero)| (*item, format!("Viagem {numero:03}.jpg")))
    .collect();
biblioteca.rename_many(&nomes)?;
assert_eq!(biblioteca.undo()?, OperationKind::Rename);
# Ok::<(), Error>(())
```

O nome é gravado como foi escrito, com a extensão ou sem ela, mas sem espaços no começo, no fim ou repetidos. O arquivo guardado não muda, e o `format` também não. Dois itens podem ter o mesmo nome. Se o mesmo item vier duas vezes, vale o último nome.

Cada chamada é uma operação só, mesmo com muitos itens, e volta inteira com um `undo`. Ele volta sempre a última operação: serve para ⌘Z. O botão "Desfazer" de um aviso precisa da função contrária com os mesmos itens, porque a pessoa pode ter feito outra coisa antes de clicar. Um app desfaz só o que ele mesmo fez. Se outro app mexeu na mesma coisa depois, a resposta é `Error::ChangedSince`, e nada é alterado: isso vale para o mesmo campo de um item, para uma pasta que ganhou conteúdo e para um item novo que alguém já organizou. O `undo` seguinte tenta a operação anterior.

Desfazer uma etiqueta nova tira só as ligações feitas ali. Se outro app também a usou, ela continua. Uma operação nova apaga o que dava para refazer. `repair` não entra no `undo`: para voltar, use a cópia que ele fez.

`with_effect(Effect::DryRun)` faz tudo igual e não grava nada.

# Procurar

```no_run
# use rookery_store::{Error, Reader};
use rookery_store::{Query, Rule, FileKind};

let leitor = Reader::open("/caminho/da/biblioteca")?;
let gatos = Query::default()
    .with(Rule::Text("gato".into()))
    .with(Rule::FileKind(FileKind::Image));
let quantos = leitor.count(&gatos)?;
let entradas = leitor.find(&gatos)?;
# Ok::<(), Error>(())
```

O texto procura em nome, etiqueta, nota e anotação, em qualquer parte da palavra, sem ligar para acento nem maiúscula. As regras valem todas juntas, ou qualquer uma com `Combine::Any`. `save_query` guarda a mesma `Query` para virar uma pasta que se preenche sozinha, e `saved_queries` devolve as que este app entende. Uma feita por um app mais novo fica guardada e fora da lista.

`ItemEntry` é pequena, para caber cem mil na memória, e traz só o que o mosaico desenha: `sequence`, `width`, `height`, `color`, `kind` e `condition`. A `sequence` é do tipo `Sequence` e serve para pedir a miniatura e o identificador. Um item sem imagem tem largura e altura zero. Para montar uma lista própria sem guardar esta inteira pelo caminho, use `for_each`, que entrega uma `ItemEntry` de cada vez. O resto vem quando for preciso:

```no_run
# use rookery_store::{Query, Error, Reader};
# let leitor = Reader::open("/caminho")?;
# let entradas = leitor.find(&Query::default())?;
if let Some(entrada) = entradas.first() {
    let imagem = leitor.thumbnail(entrada.sequence)?;
    let item = leitor.item_id(entrada.sequence)?;
    let ficha = leitor.details(item)?;
    println!("{}, {} etiquetas", ficha.name, ficha.tags.len());
}
# Ok::<(), Error>(())
```

A `ItemDetails` é lida um item de cada vez. Para mostrar o nome e o formato de uma lista inteira, leia os dois junto com ela:

```no_run
# use rookery_store::{Query, Error, Reader};
# let leitor = Reader::open("/caminho")?;
let (entradas, nomes) = leitor.find_with_names(&Query::default())?;
for indice in 0..entradas.len() {
    println!("{} ({})", nomes.name(indice), nomes.format(indice));
}

let primeiras = entradas.iter().take(10).map(|entrada| entrada.sequence);
let nomes = leitor.names(primeiras)?;
assert!(nomes.total() <= 10);
# Ok::<(), Error>(())
```

`Names` segue a ordem da lista. `name` traz a extensão, como em `gato.png`, e `format` traz só ela, como em `png`. `names` serve para uma lista que já veio de outro lugar, como o resultado de uma pesquisa por significado. Um item que foi apagado de vez entre as duas leituras fica com o nome vazio, e os outros não saem do lugar. Medido com 100 mil itens: os nomes ocupam 5 MB, e `find_with_names` leva o mesmo tempo que `find`.

| Para saber | Função |
| :- | :- |
| Os identificadores de uma pesquisa, na ordem | `item_ids` |
| A entrada de um item, ou de vários de uma vez | `entry`, `entries_for` |
| Quem usa um item | `usages` |
| As anotações presas à imagem | `annotations` |
| As etiquetas de algum item, com quantos cada uma tem fora da lixeira. Uma que só tem itens na lixeira vem com zero | `tags` |
| O que foi feito, por qual app e quando | `history` |
| O tamanho, os tipos e os apps da biblioteca | `summary` |

`fold_text` tira acento e maiúscula do mesmo jeito que a pesquisa. `FileKind::from_extension` diz se um arquivo é imagem, vídeo, fonte e assim por diante. `Period::parse` entende `hoje`, `2026-12` ou `2026-12-22` no fuso do Mac, e `format_day` faz o contrário.

# Anotar em um ponto da imagem

A nota, de `set_note`, vale para o item inteiro. Uma anotação fica presa a um ponto:

```no_run
# use rookery_store::{Author, Library, Error};
use rookery_store::Spot;

# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
# let foto = biblioteca.add("praia.jpg".as_ref())?.item();
let (clique, inicio, lado) = ((420.0, 310.0), (100.0, 50.0), (800.0, 600.0));
let ponto = Spot::new((clique.0 - inicio.0) / lado.0, (clique.1 - inicio.1) / lado.1);
if let Some(ponto) = ponto {
    let anotacao = biblioteca.create_annotation(foto, ponto, "Clarear o céu")?;
    biblioteca.edit_annotation(anotacao, "Clarear só o céu")?;
}
for anotacao in biblioteca.reader()?.annotations(foto)? {
    let x = inicio.0 + anotacao.point.x() * lado.0;
    let y = inicio.1 + anotacao.point.y() * lado.1;
    println!("{} em {x}, {y}", anotacao.text);
}
# Ok::<(), Error>(())
```

O `Spot` é relativo à imagem: `(0, 0)` é o canto de cima, à esquerda, e `(1, 1)`, o de baixo, à direita. Para guardar, divida pelo tamanho da imagem na tela; para mostrar, multiplique. Assim a anotação continua no mesmo lugar com qualquer zoom. Fora da imagem, `Spot::new` devolve `None`.

| Para | Função |
| :- | :- |
| Escrever em um ponto | `create_annotation`, que devolve o `AnnotationId` |
| Trocar o texto | `edit_annotation` |
| Levar para outro ponto | `move_annotation` |
| Tirar | `delete_annotation` |
| Ler as de um item, da mais antiga para a mais nova | `annotations`, ou o campo `annotations` da `ItemDetails` |

Cada chamada é uma operação, e volta com um `undo`. Ao arrastar, chame `move_annotation` só quando a pessoa soltar, senão cada passo vira uma operação. Um texto vazio é recusado com `Error::EmptyAnnotation`: se a pessoa apagar tudo, chame `delete_annotation`.

O arquivo original não muda. A anotação acompanha o item: continua no mesmo ponto quando `replace_content` põe outra versão, e some só quando o item é apagado de vez.

# Achar e juntar repetidos

```no_run
# use rookery_store::{Author, Library, Error};
use rookery_store::Similarity;

# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
biblioteca.prepare_duplicates(&|feitas, total| println!("{feitas} de {total}"))?;
let leitor = biblioteca.reader()?;
for grupo in leitor.duplicates()? {
    let o_que = match grupo.similarity {
        Similarity::Identical => "o mesmo arquivo",
        Similarity::Similar => "a mesma imagem, em arquivos diferentes",
    };
    println!("{} itens com {o_que}", grupo.items.len());
}
# Ok::<(), Error>(())
```

`Identical` são itens com o mesmo arquivo, de qualquer tipo. `Similar` são imagens com a mesma aparência em arquivos diferentes, como uma foto e a cópia menor que voltou de uma conversa. Um grupo de parecidos também pode ter itens com o mesmo arquivo. A lixeira fica de fora.

Os `items` vêm da imagem maior para a menor e, no mesmo tamanho, do item mais antigo para o mais novo. O primeiro costuma ser o que vale a pena manter. Os grupos com itens mais novos vêm antes.

A assinatura visual é calculada ao guardar. `prepare_duplicates` calcula as que faltam, a partir das miniaturas, e responde quantas fez: serve para uma biblioteca feita por uma versão anterior. Com tudo em dia, ela volta na hora. As duas funções leem a biblioteca inteira, então chame fora da linha que desenha a tela. Se o arquivo das miniaturas estiver danificado, a biblioteca abre do mesmo jeito, mas `duplicates` pode mostrar só os `Identical`, e `prepare_duplicates` responde com `Error::Database`. `rookery repair` refaz esse arquivo a partir dos originais.

**`Similar` é uma sugestão.** Uma foto girada, recortada ou com outra proporção não é achada. Duas fotos seguidas da mesma cena quase sempre ficam separadas, mas podem cair no mesmo grupo se a câmera não se mexeu, e texturas lisas da mesma cor também. Mostre as imagens e espere a pessoa escolher. Nada é juntado sem uma chamada a `merge_duplicates`.

Para achar imagens de assunto parecido, e não cópias, use `parecidos`, do `rookery-search`.

```no_run
# use rookery_store::{Author, Library, Error, ItemId};
# let mut biblioteca = Library::open("/caminho", Author::screen("galeria"))?;
# let escolhidos: Vec<ItemId> = Vec::new();
if let Some(fica) = escolhidos.first() {
    biblioteca.merge_duplicates(*fica, &escolhidos)?;
}
biblioteca.undo()?;
# Ok::<(), Error>(())
```

`merge_duplicates` mantém o primeiro item e manda os outros para a lixeira. O que fica pode vir na lista também: ele é ignorado. O que ele ganha:

| Dado | Como é somado |
| :- | :- |
| Pastas e etiquetas | As de todos |
| Anotações | As de todos, nos mesmos pontos, sem repetir |
| Nota | A de cada um, uma embaixo da outra. A que já está inteira na outra não se repete |
| Avaliação | A maior |
| Endereço de onde veio | O próprio. Se estiver vazio, o do outro |

O nome não muda. É uma operação só, e um `undo` devolve todos como estavam. Se outro app mexeu em um dos itens depois disso, `redo` responde `Error::ChangedSince` e nada muda: chame `merge_duplicates` de novo, para levar também o que ele escreveu. Se um item já estiver na lixeira, a resposta é `Error::ItemNotFound` e nada muda. Um documento que usa um item que saiu continua apontando para ele: olhe os `usages` antes, como em "Saber quem usa um item".

# Saber o que os outros mudaram

```no_run
# use rookery_store::{Error, Reader};
use std::time::Duration;

let leitor = Reader::open("/caminho/da/biblioteca")?;
let mut vigia = leitor.watcher()?;
let mut visto = leitor.last_change()?;
while vigia.wait(Duration::from_secs(60))? {
    for mudanca in leitor.changes_since(visto)? {
        visto = mudanca.number;
    }
}
# Ok::<(), Error>(())
```

`Watcher` dorme até alguém gravar e não gasta processador enquanto espera. Use em uma linha à parte. O guia `exemplo.md` mostra como ligar o aviso à tela.

Depois de uma restauração, aparece uma mudança `ChangeKind::RolledBack`: leia tudo de novo.

# Dados de cada app

`set_data`, `delete_data` e `app_folder` só alcançam os dados do app que abriu a biblioteca. `data` lê os de qualquer um. Nada disso entra no histórico nem no `undo`. O guia `cli.md` usa os dois para o terminal saber o que está escolhido na janela.

# Saber quem usa um item

Um documento que mostra um item, como uma página com uma foto, avisa a biblioteca. Guarde no documento o identificador do item: ele não muda quando o item troca de nome, de pasta ou de conteúdo.

```no_run
# use rookery_store::{Author, Library, Error};
# let mut biblioteca = Library::open("/caminho", Author::screen("caderno"))?;
# let foto = biblioteca.add("gato.png".as_ref())?.item();
biblioteca.set_usages("Viagem.md", &[foto])?;
let usos = biblioteca.reader()?.usages(foto)?;
for uso in &usos {
    println!("{} usa em {}", uso.app, uso.document);
}
# Ok::<(), Error>(())
```

`set_usages` recebe todos os itens que o documento usa agora e troca a lista anterior dele. Chame de novo quando o documento mudar, e com a lista vazia quando ele for apagado. A `ItemDetails` também traz os `usages`: olhe antes de mandar para a lixeira, para avisar a pessoa. A lixeira nunca apaga de vez um item em uso.

# Apagar

`move_to_trash` e `restore_from_trash` não tocam nos arquivos. Se um item da lista já estiver onde deveria chegar, a resposta é `Error::ItemNotFound` e nenhum item muda: leia a lista de novo e tente com o que sobrou. `empty_trash(TRASH_RETENTION)` apaga de vez o que está lá há mais de 30 dias e ninguém usa. Se um arquivo não puder ser apagado, a limpeza seguinte tenta de novo, e o conserto não o traz de volta. O que ainda dá para desfazer nos últimos 30 dias continua guardado, a menos que o item inteiro tenha sido apagado.

# Copiar, conferir e consertar

```no_run
# use rookery_store::{Library, Error};
use rookery_store::{Author, Effect, CheckDepth, repair, check};

let pasta = "/caminho/da/biblioteca".as_ref();
let exame = check(pasta, CheckDepth::Full, &|_, _| {})?;
if !exame.is_ok() {
    let plano = repair(pasta, Author::terminal("rookery"), Effect::DryRun, &|_, _| {})?;
    let feito = repair(pasta, Author::terminal("rookery"), Effect::Apply, &|_, _| {})?;
}
# Ok::<(), Error>(())
```

`check` não altera nada e funciona com os apps abertos. `repair` pede os apps fechados, guarda uma cópia do banco e só então muda. Um arquivo sem registro volta como item, na pasta Recuperados. Um original perdido é marcado, e volta com uma cópia ou guardando o mesmo arquivo de novo. O que não deu para ler ou tirar vem em `remaining`. Atalhos dentro de `originals/` são ignorados.

Só conta como danificado o que o SQLite confirma. Se o banco, as miniaturas ou uma cópia estão ocupados por outro programa ou sem permissão, `check` e `repair` respondem com o erro, e nada é apagado nem trocado.

Miniaturas danificadas são refeitas a partir dos arquivos. As antigas vão para `copias/` se faltar o original de alguma foto ou se o banco também precisou ser trocado, porque podem ser a única imagem que restou. O caminho vem em `set_aside_thumbnails`. Ao abrir, uma biblioteca com o cabeçalho das miniaturas danificado também as põe em `copias/`.

Se o programa foi fechado à força enquanto criava a biblioteca, o exame diz `OutdatedFormat { version: 0 }`. Não é dano: abrir de novo ou consertar termina a criação.

Quando o banco volta de uma cópia, pode sobrar a miniatura de uma foto que ele não conhece mais. Se o original estiver na pasta, a foto volta para Recuperados com a miniatura que já tinha. Se não estiver, `repair` guarda a miniatura como imagem em uma pasta dentro de `copias/`, e `rescued_thumbnails` diz onde e quantas são. Mostre isso à pessoa: pode ser tudo o que restou da foto.

`RestartedEmpty` avisa que o banco é novo e não tem nada, mas `copias/` guarda uma cópia de antes com conteúdo. Conteúdo é item, pasta, etiqueta, pesquisa salva, anotação ou dado de app, mesmo na lixeira. `repair` volta a essa cópia e guarda o banco vazio.

`recovery` diz de onde veio o banco quando `repair` precisa trocá-lo. `Recovery::CopyOutcome` é a cópia mais nova com conteúdo, com a data e o número de itens: as vazias são puladas. `Recovery::EmptyBackup` e `Recovery::NewDatabase` dizem que não havia de onde trazer pastas, etiquetas e nomes, e os arquivos entram na pasta Recuperados. Mostre isso à pessoa. Com `Effect::DryRun`, `recovery` diz o que aconteceria.

`Reader::backup_from_another_library` acha a mesma cópia quando o banco já tem coisas novas, e diz de quando ela é e quantos itens tem. É um aviso, e não um problema: o exame continua sem nada a dizer, e `repair` não troca o banco. Mostre a data e a quantidade, e deixe a pessoa escolher. `restore` troca o banco atual por essa cópia e guarda o atual antes.

`is_repairable` diz se um problema se resolve sozinho. `Author::maintenance` marca no histórico o que foi feito por uma ferramenta de manutenção. `in_use` diz se algum programa está com a biblioteca aberta.

`rebuild_thumbnails` e `rebuild_text_index` recriam, a partir dos arquivos, o que pode ser recriado.

**Miniaturas feitas até a `v0.1.1`.** Elas ignoravam o perfil de cor do arquivo, então as fotos em Display P3, como as do iPhone, ficaram com a cor um pouco errada. As miniaturas guardadas continuam assim: o Rookery não refaz nada sozinho. Para corrigir, chame `rebuild_thumbnails(ThumbnailScope::All, …)` uma vez, ou rode `rookery rebuild`. Isso lê todos os arquivos e refaz a miniatura, a cor média, os tons e a assinatura visual de cada um. Até lá, a mesma foto guardada antes e depois da atualização pode não aparecer em `duplicates`.

`back_up_today` guarda o banco uma vez por dia e deixa as sete cópias mais novas. Só apaga cópias desta mesma biblioteca: se o banco recomeçou, as de antes ficam. Se as sete estiverem vazias, a última com conteúdo também fica. `back_up_to` faz uma biblioteca inteira em outra pasta e confere cada arquivo copiado. O banco só aparece no fim, então uma cópia interrompida não abre, e pedir de novo para a mesma pasta continua de onde parou.

`restore` volta a uma cópia inteira ou ao banco de um dia. Antes, guarda em `copias/` o banco atual e a pasta de cada app que vai trocar. `CopySummary` conta os arquivos que faltavam e os que estavam alterados.

# Quando dá errado

Todo `Error` escrito diz o que houve e o que fazer. Para mostrar em dois lugares, use `what_happened`, que devolve uma `String`, e `next_step`, que devolve um texto fixo:

```
use rookery_store::Error;

let erro = Error::LibraryInUse;
assert_eq!(erro.what_happened(), "outro programa está usando a biblioteca");
assert_eq!(erro.next_step(), "feche os apps e tente de novo");
```
