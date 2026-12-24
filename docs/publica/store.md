Guarda os arquivos da biblioteca, organiza, procura, desfaz, copia, confere e conserta.

Uma biblioteca é uma pasta:

| Nome | O que tem |
| :- | :- |
| `rookery.db` | Itens, pastas, etiquetas, versões, histórico e dados de cada app |
| `miniaturas.db` | Miniaturas de 256 px e a assinatura visual de cada uma. Se for apagado, dá para refazer |
| `originais/` | Os arquivos intactos, só para leitura, com a impressão digital no nome |
| `apps/` | Uma pasta para cada app guardar o que é só dele |
| `copias/` | O banco de cada um dos últimos sete dias e de antes de cada mudança grande. Também guarda um original que apareceu alterado |

`Biblioteca` grava. `Leitor` só lê, e cada linha de trabalho abre o seu. Quem precisa entregar um a várias linhas, como o `Acervo` do mosaico, põe o `Leitor` em um `Mutex`. Vários programas podem usar a mesma pasta ao mesmo tempo.

# Abrir

`abrir` nunca cria uma biblioteca nova: se a pasta foi movida ou o disco saiu, responde `Erro::BibliotecaNaoEncontrada`, e o app pede o novo caminho. `abrir_ou_criar` é para a primeira vez, e recusa uma pasta que já tem outros arquivos. Se o banco sumiu ou está vazio e a biblioteca já foi usada, a resposta das duas é `Erro::BancoPerdido`, e nada é escrito: abrir assim começaria uma biblioteca nova por cima da antiga. Basta um sinal de uso, como um original, uma cópia, a pasta de um app ou as miniaturas. Mostre o erro e deixe a pessoa decidir pelo `rookery repair`, que volta à melhor cópia. O `caminho` de `BancoPerdido` é o do arquivo `rookery.db`, e não o da pasta.

Quem recebe esse conselho precisa do programa `rookery`, que não vem com o app. O guia da linha de comando mostra como instalar. Se as pessoas do seu app não usam o terminal, ofereça o conserto na tela, com `consertar`.

Uma biblioteca de um formato antigo é atualizada ao abrir, com uma cópia do banco antes. Essa cópia nunca é apagada nem trocada por outra. Com `Autor::manutencao`, ela não é atualizada, e a resposta é `Erro::FormatoAntigo`.

`Ajustes::lembrar` anota onde a biblioteca está, para as linhas de comando e os outros apps a acharem sem perguntar. `Ajustes::biblioteca` lê essa anotação. Ela fica em `~/Library/Application Support/Rookery`, a mesma para todos os apps. Nos testes, use `Ajustes::em` com uma pasta provisória.

Abra com o caminho inteiro. Com um caminho relativo, como `./biblioteca`, os caminhos dos originais também saem relativos. `std::path::absolute` resolve.

O `Autor` diz qual app está mexendo e por onde, pela tela ou pelo terminal. Ele aparece no histórico.

```no_run
use rookery_store::{Ajustes, Autor, Biblioteca};

let autor = Autor::tela("galeria");
let biblioteca = Biblioteca::abrir_ou_criar("/caminho/da/biblioteca", autor)?;
if let Some(ajustes) = Ajustes::do_usuario() {
    ajustes.lembrar(biblioteca.id(), biblioteca.pasta())?;
}
# Ok::<(), rookery_store::Erro>(())
```

# Guardar

```no_run
# use rookery_store::{Autor, Biblioteca, Erro};
# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
let guardado = biblioteca.guardar("gato.png".as_ref())?;
let caminho = biblioteca.original(guardado.item())?;
# Ok::<(), Erro>(())
```

`guardar` sempre cria um item, e `item()` é sempre o item novo:

| Resposta | O que aconteceu |
| :- | :- |
| `Guardado::Novo` | O conteúdo não estava na biblioteca |
| `Guardado::Repetido` | O mesmo conteúdo já estava lá, mesmo que só na lixeira ou em uma versão antiga. O item novo tem nome, pastas e etiquetas próprios, usa o original que já existia, e o espaço não aumenta |

Use `Repetido` para avisar a pessoa. O que fazer com os dois itens está em "Achar e juntar repetidos".

Copiar e reduzir imagens é a parte demorada. Para guardar muitas, chame `Biblioteca::preparar` em várias linhas e passe o resultado para `registrar`, que grava tudo de uma vez. A biblioteca já precisa existir: na primeira vez, chame `abrir_ou_criar` antes de `preparar`.

```no_run
# use rookery_store::{Autor, Biblioteca, Erro, Preparado};
# let pasta = "/caminho";
use std::path::PathBuf;

use rookery_store::em_paralelo;

let fotos: Vec<PathBuf> = vec!["um.jpg".into(), "dois.jpg".into()];
let andamento = |feitas, total| println!("{feitas} de {total}");
let preparadas = em_paralelo(&fotos, &andamento, |foto| {
    Biblioteca::preparar(pasta.as_ref(), foto)
});
let prontas: Vec<Preparado> = preparadas.into_iter().filter_map(Result::ok).collect();
let sem_imagem = prontas.iter().filter(|foto| !foto.tem_miniatura()).count();
let mut biblioteca = Biblioteca::abrir(pasta, Autor::tela("galeria"))?;
biblioteca.registrar(&prontas)?;
# Ok::<(), Erro>(())
```

`em_paralelo` divide uma lista entre os núcleos do Mac e responde na mesma ordem. `tem_miniatura` diz se deu para desenhar uma prévia. Os tipos de arquivo que têm prévia estão no guia do `rookery-preview`.

Só dá para guardar um arquivo que está no disco. Para uma imagem colada ou baixada, grave em um arquivo provisório, com o nome que o item deve ter, e guarde esse arquivo.

O original nunca muda. Uma edição entra com `trocar_conteudo`, que guarda a versão anterior.

Guardar de novo um arquivo cujo original sumiu ou foi alterado repõe o original em todos os itens que o usam.

# Organizar e desfazer

```no_run
# use rookery_store::{Autor, Avaliacao, Biblioteca, Erro};
# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
# let item = biblioteca.guardar("gato.png".as_ref())?.item();
let pasta = biblioteca.criar_pasta("Viagem", None)?;
biblioteca.por_na_pasta(&[item], pasta)?;
biblioteca.etiquetar(&[item], &["gato", "rua"])?;
biblioteca.avaliar(&[item], Avaliacao::MAIOR)?;
biblioteca.desfazer()?;
biblioteca.refazer()?;
# Ok::<(), Erro>(())
```

| Assunto | Funções |
| :- | :- |
| Item | `renomear`, `renomear_varios`, `anotar`, `avaliar`, `dizer_de_onde_veio` |
| Etiqueta | `etiquetar`, `tirar_etiqueta`, `renomear_etiqueta`, que junta duas quando o nome novo já existe |
| Pasta | `criar_pasta`, `renomear_pasta`, `mover_pasta`, `apagar_pasta`, `trazer_pasta`, `por_na_pasta`, `tirar_da_pasta` |
| Pesquisa salva | `salvar_consulta`, `apagar_consulta` |

`Leitor::pastas` devolve todas as pastas em uma lista só. `mae` diz dentro de qual cada uma está, e `itens`, quantos ela tem direto, sem contar a lixeira. Para mostrar o conteúdo de uma, procure com `Regra::Pasta`, que traz também o que está nas pastas de dentro. Para o número ao lado do nome combinar com isso, use `contar` com a mesma regra. A lista vem em ordem alfabética, e não de árvore. Duas pastas podem ter o mesmo nome: `criar_pasta` não junta. Os identificadores das pastas de um item ficam na `Ficha`, em `pastas`.

Para trazer uma pasta do disco sem repetir a que já existe, procure antes com `achar_pasta`:

```
# use rookery_store::{Autor, Biblioteca, Erro, PastaId};
# let raiz = tempfile::tempdir().expect("a pasta temporária aceita escrita");
# let mut biblioteca = Biblioteca::abrir_ou_criar(raiz.path(), Autor::tela("galeria"))?;
fn trazer(biblioteca: &mut Biblioteca, nome: &str) -> Result<PastaId, Erro> {
    match biblioteca.leitor()?.achar_pasta(nome, None)? {
        Some(pasta) => Ok(pasta),
        None => biblioteca.criar_pasta(nome, None),
    }
}

let do_finder = "Fe\u{301}rias  2026";
let primeira = trazer(&mut biblioteca, do_finder)?;
assert_eq!(trazer(&mut biblioteca, do_finder)?, primeira);
assert_eq!(biblioteca.leitor()?.pastas()?.len(), 1);
# Ok::<(), Erro>(())
```

Não compare o nome do disco com o de `pastas`: `criar_pasta` junta os espaços repetidos e grava cada acento em uma letra só, e o Finder pode separar os dois. `achar_pasta` usa a mesma regra. Acento e maiúscula contam: "Avó" não acha "Avô", nem "avó". O segundo valor diz dentro de qual pasta procurar, e `None` é fora de todas. Uma pasta apagada não aparece. Se houver duas iguais, vem a mais antiga. Procurar e criar são duas chamadas: se dois apps trouxerem a mesma pasta no mesmo instante, ainda podem nascer duas.

`apagar_pasta` leva junto as pastas de dentro, e nunca os itens: eles continuam na biblioteca e nas outras pastas em que estavam. `trazer_pasta` traz de volta a pasta, as que foram com ela e os itens de cada uma:

```
# use rookery_store::{Autor, Biblioteca, Erro};
# let raiz = tempfile::tempdir().expect("a pasta temporária aceita escrita");
# let foto = raiz.path().join("praia.txt");
# std::fs::write(&foto, "praia").expect("a pasta temporária aceita escrita");
# let mut biblioteca = Biblioteca::abrir_ou_criar(raiz.path().join("b"), Autor::tela("galeria"))?;
# let item = biblioteca.guardar(&foto)?.item();
let viagem = biblioteca.criar_pasta("Viagem", None)?;
let praia = biblioteca.criar_pasta("Praia", Some(viagem))?;
biblioteca.por_na_pasta(&[item], praia)?;

biblioteca.apagar_pasta(viagem)?;
let leitor = biblioteca.leitor()?;
assert!(leitor.pastas()?.is_empty());
assert_eq!(leitor.quantos()?, 1);

biblioteca.trazer_pasta(viagem)?;
assert_eq!(leitor.pastas()?.len(), 2);
assert_eq!(leitor.ficha(item)?.pastas, [praia]);
# Ok::<(), Erro>(())
```

Etiquetas com maiúsculas diferentes são a mesma, e com acentos diferentes, não: "Rua" e "rua" se juntam, "avo" e "avó" não.

`Avaliacao::nova` aceita de 0 a 5, e `estrelas` devolve o número.

Para dar um nome a cada item, use `renomear_varios`. Se um nome estiver vazio ou um item não existir, nenhum muda:

```no_run
# use rookery_store::{Autor, Biblioteca, Consulta, Erro, Gesto};
# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
# let itens = biblioteca.leitor()?.identificadores(&Consulta::default())?;
let nomes: Vec<_> = itens
    .iter()
    .zip(1..)
    .map(|(item, numero)| (*item, format!("Viagem {numero:03}.jpg")))
    .collect();
biblioteca.renomear_varios(&nomes)?;
assert_eq!(biblioteca.desfazer()?, Gesto::Renomear);
# Ok::<(), Erro>(())
```

O nome é gravado como foi escrito, com a extensão ou sem ela, mas sem espaços no começo, no fim ou repetidos. O arquivo guardado não muda, e o `formato` também não. Dois itens podem ter o mesmo nome. Se o mesmo item vier duas vezes, vale o último nome.

Cada chamada é uma operação só, mesmo com muitos itens, e volta inteira com um `desfazer`. Ele volta sempre a última operação: serve para ⌘Z. O botão "Desfazer" de um aviso precisa da função contrária com os mesmos itens, porque a pessoa pode ter feito outra coisa antes de clicar. Um app desfaz só o que ele mesmo fez. Se outro app mexeu na mesma coisa depois, a resposta é `Erro::MudouDepois`, e nada é alterado: isso vale para o mesmo campo de um item, para uma pasta que ganhou conteúdo e para um item novo que alguém já organizou. O `desfazer` seguinte tenta a operação anterior.

Desfazer uma etiqueta nova tira só as ligações feitas ali. Se outro app também a usou, ela continua. Uma operação nova apaga o que dava para refazer. `consertar` não entra no `desfazer`: para voltar, use a cópia que ele fez.

`com_efeito(Efeito::Simular)` faz tudo igual e não grava nada.

# Procurar

```no_run
# use rookery_store::{Erro, Leitor};
use rookery_store::{Consulta, Regra, Tipo};

let leitor = Leitor::abrir("/caminho/da/biblioteca")?;
let gatos = Consulta::default()
    .com(Regra::Texto("gato".into()))
    .com(Regra::Tipo(Tipo::Imagem));
let quantos = leitor.contar(&gatos)?;
let entradas = leitor.procurar(&gatos)?;
# Ok::<(), Erro>(())
```

O texto procura em nome, etiqueta, nota e anotação, em qualquer parte da palavra, sem ligar para acento nem maiúscula. As regras valem todas juntas, ou qualquer uma com `Juncao::Qualquer`. `salvar_consulta` guarda a mesma `Consulta` para virar uma pasta que se preenche sozinha, e `consultas_salvas` devolve as que este app entende. Uma feita por um app mais novo fica guardada e fora da lista.

`Entrada` é pequena, para caber cem mil na memória, e traz só o que o mosaico desenha: `ordem`, `largura`, `altura`, `cor`, `tipo` e `situacao`. A `ordem` é do tipo `Ordem` e serve para pedir a miniatura e o identificador. Um item sem imagem tem largura e altura zero. Para montar uma lista própria sem guardar esta inteira pelo caminho, use `percorrer`, que entrega uma `Entrada` de cada vez. O resto vem quando for preciso:

```no_run
# use rookery_store::{Consulta, Erro, Leitor};
# let leitor = Leitor::abrir("/caminho")?;
# let entradas = leitor.procurar(&Consulta::default())?;
if let Some(entrada) = entradas.first() {
    let imagem = leitor.miniatura(entrada.ordem)?;
    let item = leitor.identificador(entrada.ordem)?;
    let ficha = leitor.ficha(item)?;
    println!("{}, {} etiquetas", ficha.nome, ficha.etiquetas.len());
}
# Ok::<(), Erro>(())
```

A `Ficha` é lida um item de cada vez. Para mostrar o nome e o formato de uma lista inteira, leia os dois junto com ela:

```no_run
# use rookery_store::{Consulta, Erro, Leitor};
# let leitor = Leitor::abrir("/caminho")?;
let (entradas, nomes) = leitor.procurar_com_nomes(&Consulta::default())?;
for indice in 0..entradas.len() {
    println!("{} ({})", nomes.nome(indice), nomes.formato(indice));
}

let primeiras = entradas.iter().take(10).map(|entrada| entrada.ordem);
let nomes = leitor.nomes(primeiras)?;
assert!(nomes.quantos() <= 10);
# Ok::<(), Erro>(())
```

`Nomes` segue a ordem da lista. `nome` traz a extensão, como em `gato.png`, e `formato` traz só ela, como em `png`. `nomes` serve para uma lista que já veio de outro lugar, como o resultado de uma pesquisa por significado. Um item que foi apagado de vez entre as duas leituras fica com o nome vazio, e os outros não saem do lugar. Medido com 100 mil itens: os nomes ocupam 5 MB, e `procurar_com_nomes` leva o mesmo tempo que `procurar`.

| Para saber | Função |
| :- | :- |
| Os identificadores de uma pesquisa, na ordem | `identificadores` |
| A entrada de um item, ou de vários de uma vez | `entrada`, `entradas_de` |
| Quem usa um item | `usos` |
| As anotações presas à imagem | `anotacoes` |
| As etiquetas de algum item, com quantos cada uma tem fora da lixeira. Uma que só tem itens na lixeira vem com zero | `etiquetas` |
| O que foi feito, por qual app e quando | `historico` |
| O tamanho, os tipos e os apps da biblioteca | `resumo` |

`simplificar` tira acento e maiúscula do mesmo jeito que a pesquisa. `Tipo::da_extensao` diz se um arquivo é imagem, vídeo, fonte e assim por diante. `Periodo::ler` entende `hoje`, `2026-12` ou `2026-12-22` no fuso do Mac, e `dia_escrito` faz o contrário.

# Anotar em um ponto da imagem

A nota, de `anotar`, vale para o item inteiro. Uma anotação fica presa a um ponto:

```no_run
# use rookery_store::{Autor, Biblioteca, Erro};
use rookery_store::Ponto;

# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
# let foto = biblioteca.guardar("praia.jpg".as_ref())?.item();
let (clique, inicio, lado) = ((420.0, 310.0), (100.0, 50.0), (800.0, 600.0));
let ponto = Ponto::novo((clique.0 - inicio.0) / lado.0, (clique.1 - inicio.1) / lado.1);
if let Some(ponto) = ponto {
    let anotacao = biblioteca.criar_anotacao(foto, ponto, "Clarear o céu")?;
    biblioteca.mudar_anotacao(anotacao, "Clarear só o céu")?;
}
for anotacao in biblioteca.leitor()?.anotacoes(foto)? {
    let x = inicio.0 + anotacao.ponto.x() * lado.0;
    let y = inicio.1 + anotacao.ponto.y() * lado.1;
    println!("{} em {x}, {y}", anotacao.texto);
}
# Ok::<(), Erro>(())
```

O `Ponto` é relativo à imagem: `(0, 0)` é o canto de cima, à esquerda, e `(1, 1)`, o de baixo, à direita. Para guardar, divida pelo tamanho da imagem na tela; para mostrar, multiplique. Assim a anotação continua no mesmo lugar com qualquer zoom. Fora da imagem, `Ponto::novo` devolve `None`.

| Para | Função |
| :- | :- |
| Escrever em um ponto | `criar_anotacao`, que devolve o `AnotacaoId` |
| Trocar o texto | `mudar_anotacao` |
| Levar para outro ponto | `mover_anotacao` |
| Tirar | `apagar_anotacao` |
| Ler as de um item, da mais antiga para a mais nova | `anotacoes`, ou o campo `anotacoes` da `Ficha` |

Cada chamada é uma operação, e volta com um `desfazer`. Ao arrastar, chame `mover_anotacao` só quando a pessoa soltar, senão cada passo vira uma operação. Um texto vazio é recusado com `Erro::AnotacaoVazia`: se a pessoa apagar tudo, chame `apagar_anotacao`.

O arquivo original não muda. A anotação acompanha o item: continua no mesmo ponto quando `trocar_conteudo` põe outra versão, e some só quando o item é apagado de vez.

# Achar e juntar repetidos

```no_run
# use rookery_store::{Autor, Biblioteca, Erro};
use rookery_store::Repeticao;

# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
biblioteca.preparar_repetidos(&|feitas, total| println!("{feitas} de {total}"))?;
let leitor = biblioteca.leitor()?;
for grupo in leitor.repetidos()? {
    let o_que = match grupo.repeticao {
        Repeticao::Iguais => "o mesmo arquivo",
        Repeticao::Parecidos => "a mesma imagem, em arquivos diferentes",
    };
    println!("{} itens com {o_que}", grupo.itens.len());
}
# Ok::<(), Erro>(())
```

`Iguais` são itens com o mesmo arquivo, de qualquer tipo. `Parecidos` são imagens com a mesma aparência em arquivos diferentes, como uma foto e a cópia menor que voltou de uma conversa. Um grupo de parecidos também pode ter itens com o mesmo arquivo. A lixeira fica de fora.

Os `itens` vêm da imagem maior para a menor e, no mesmo tamanho, do item mais antigo para o mais novo. O primeiro costuma ser o que vale a pena manter. Os grupos com itens mais novos vêm antes.

A assinatura visual é calculada ao guardar. `preparar_repetidos` calcula as que faltam, a partir das miniaturas, e responde quantas fez: serve para uma biblioteca feita por uma versão anterior. Com tudo em dia, ela volta na hora. As duas funções leem a biblioteca inteira, então chame fora da linha que desenha a tela. Se o arquivo das miniaturas estiver danificado, a biblioteca abre do mesmo jeito, mas `repetidos` pode mostrar só os `Iguais`, e `preparar_repetidos` responde com `Erro::Banco`. `rookery repair` refaz esse arquivo a partir dos originais.

**`Parecidos` é uma sugestão.** Uma foto girada, recortada ou com outra proporção não é achada. Duas fotos seguidas da mesma cena quase sempre ficam separadas, mas podem cair no mesmo grupo se a câmera não se mexeu, e texturas lisas da mesma cor também. Mostre as imagens e espere a pessoa escolher. Nada é juntado sem uma chamada a `juntar`.

Para achar imagens de assunto parecido, e não cópias, use `parecidos`, do `rookery-search`.

```no_run
# use rookery_store::{Autor, Biblioteca, Erro, ItemId};
# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("galeria"))?;
# let escolhidos: Vec<ItemId> = Vec::new();
if let Some(fica) = escolhidos.first() {
    biblioteca.juntar(*fica, &escolhidos)?;
}
biblioteca.desfazer()?;
# Ok::<(), Erro>(())
```

`juntar` mantém o primeiro item e manda os outros para a lixeira. O que fica pode vir na lista também: ele é ignorado. O que ele ganha:

| Dado | Como é somado |
| :- | :- |
| Pastas e etiquetas | As de todos |
| Anotações | As de todos, nos mesmos pontos, sem repetir |
| Nota | A de cada um, uma embaixo da outra. A que já está inteira na outra não se repete |
| Avaliação | A maior |
| Endereço de onde veio | O próprio. Se estiver vazio, o do outro |

O nome não muda. É uma operação só, e um `desfazer` devolve todos como estavam. Se outro app mexeu em um dos itens depois disso, `refazer` responde `Erro::MudouDepois` e nada muda: chame `juntar` de novo, para levar também o que ele escreveu. Se um item já estiver na lixeira, a resposta é `Erro::ItemInexistente` e nada muda. Um documento que usa um item que saiu continua apontando para ele: olhe os `usos` antes, como em "Saber quem usa um item".

# Saber o que os outros mudaram

```no_run
# use rookery_store::{Erro, Leitor};
use std::time::Duration;

let leitor = Leitor::abrir("/caminho/da/biblioteca")?;
let mut vigia = leitor.vigia()?;
let mut visto = leitor.ultima_mudanca()?;
while vigia.esperar(Duration::from_secs(60))? {
    for mudanca in leitor.mudancas_desde(visto)? {
        visto = mudanca.numero;
    }
}
# Ok::<(), Erro>(())
```

`Vigia` dorme até alguém gravar e não gasta processador enquanto espera. Use em uma linha à parte. O guia `exemplo.md` mostra como ligar o aviso à tela.

Depois de uma restauração, aparece uma mudança `Acao::Restaurou`: leia tudo de novo.

# Dados de cada app

`guardar_dado`, `apagar_dado` e `pasta_do_app` só alcançam os dados do app que abriu a biblioteca. `dado` lê os de qualquer um. Nada disso entra no histórico nem no `desfazer`. O guia `cli.md` usa os dois para o terminal saber o que está escolhido na janela.

# Saber quem usa um item

Um documento que mostra um item, como uma página com uma foto, avisa a biblioteca. Guarde no documento o identificador do item: ele não muda quando o item troca de nome, de pasta ou de conteúdo.

```no_run
# use rookery_store::{Autor, Biblioteca, Erro};
# let mut biblioteca = Biblioteca::abrir("/caminho", Autor::tela("caderno"))?;
# let foto = biblioteca.guardar("gato.png".as_ref())?.item();
biblioteca.dizer_usos("Viagem.md", &[foto])?;
let usos = biblioteca.leitor()?.usos(foto)?;
for uso in &usos {
    println!("{} usa em {}", uso.app, uso.documento);
}
# Ok::<(), Erro>(())
```

`dizer_usos` recebe todos os itens que o documento usa agora e troca a lista anterior dele. Chame de novo quando o documento mudar, e com a lista vazia quando ele for apagado. A `Ficha` também traz os `usos`: olhe antes de mandar para a lixeira, para avisar a pessoa. A lixeira nunca apaga de vez um item em uso.

# Apagar

`mandar_para_lixeira` e `trazer_da_lixeira` não tocam nos arquivos. Se um item da lista já estiver onde deveria chegar, a resposta é `Erro::ItemInexistente` e nenhum item muda: leia a lista de novo e tente com o que sobrou. `esvaziar_lixeira(PRAZO_DA_LIXEIRA)` apaga de vez o que está lá há mais de 30 dias e ninguém usa. Se um arquivo não puder ser apagado, a limpeza seguinte tenta de novo, e o conserto não o traz de volta. O que ainda dá para desfazer nos últimos 30 dias continua guardado, a menos que o item inteiro tenha sido apagado.

# Copiar, conferir e consertar

```no_run
# use rookery_store::{Biblioteca, Erro};
use rookery_store::{Autor, Efeito, Rigor, consertar, examinar};

let pasta = "/caminho/da/biblioteca".as_ref();
let exame = examinar(pasta, Rigor::Completo, &|_, _| {})?;
if !exame.tudo_bem() {
    let plano = consertar(pasta, Autor::terminal("rookery"), Efeito::Simular, &|_, _| {})?;
    let feito = consertar(pasta, Autor::terminal("rookery"), Efeito::Gravar, &|_, _| {})?;
}
# Ok::<(), Erro>(())
```

`examinar` não altera nada e funciona com os apps abertos. `consertar` pede os apps fechados, guarda uma cópia do banco e só então muda. Um arquivo sem registro volta como item, na pasta Recuperados. Um original perdido é marcado, e volta com uma cópia ou guardando o mesmo arquivo de novo. O que não deu para ler ou tirar vem em `ficaram`. Atalhos dentro de `originais/` são ignorados.

Só conta como danificado o que o SQLite confirma. Se o banco, as miniaturas ou uma cópia estão ocupados por outro programa ou sem permissão, `examinar` e `consertar` respondem com o erro, e nada é apagado nem trocado.

Miniaturas danificadas são refeitas a partir dos arquivos. As antigas vão para `copias/` se faltar o original de alguma foto ou se o banco também precisou ser trocado, porque podem ser a única imagem que restou. O caminho vem em `miniaturas_de_lado`. Ao abrir, uma biblioteca com o cabeçalho das miniaturas danificado também as põe em `copias/`.

Se o programa foi fechado à força enquanto criava a biblioteca, o exame diz `FormatoAntigo { versao: 0 }`. Não é dano: abrir de novo ou consertar termina a criação.

Quando o banco volta de uma cópia, pode sobrar a miniatura de uma foto que ele não conhece mais. Se o original estiver na pasta, a foto volta para Recuperados com a miniatura que já tinha. Se não estiver, `consertar` guarda a miniatura como imagem em uma pasta dentro de `copias/`, e `miniaturas_salvas` diz onde e quantas são. Mostre isso à pessoa: pode ser tudo o que restou da foto.

`RecomecouVazia` avisa que o banco é novo e não tem nada, mas `copias/` guarda uma cópia de antes com conteúdo. Conteúdo é item, pasta, etiqueta, pesquisa salva, anotação ou dado de app, mesmo na lixeira. `consertar` volta a essa cópia e guarda o banco vazio.

`volta` diz de onde veio o banco quando `consertar` precisa trocá-lo. `Volta::Copia` é a cópia mais nova com conteúdo, com a data e o número de itens: as vazias são puladas. `Volta::CopiaVazia` e `Volta::BancoNovo` dizem que não havia de onde trazer pastas, etiquetas e nomes, e os arquivos entram na pasta Recuperados. Mostre isso à pessoa. Com `Efeito::Simular`, `volta` diz o que aconteceria.

`Leitor::copia_de_outra_biblioteca` acha a mesma cópia quando o banco já tem coisas novas, e diz de quando ela é e quantos itens tem. É um aviso, e não um problema: o exame continua sem nada a dizer, e `consertar` não troca o banco. Mostre a data e a quantidade, e deixe a pessoa escolher. `restaurar` troca o banco atual por essa cópia e guarda o atual antes.

`tem_conserto` diz se um problema se resolve sozinho. `Autor::manutencao` marca no histórico o que foi feito por uma ferramenta de manutenção. `em_uso` diz se algum programa está com a biblioteca aberta.

`refazer_miniaturas` e `refazer_busca` recriam, a partir dos arquivos, o que pode ser recriado.

**Miniaturas feitas até a `v0.1.1`.** Elas ignoravam o perfil de cor do arquivo, então as fotos em Display P3, como as do iPhone, ficaram com a cor um pouco errada. As miniaturas guardadas continuam assim: o Rookery não refaz nada sozinho. Para corrigir, chame `refazer_miniaturas(Quais::Todas, …)` uma vez, ou rode `rookery rebuild`. Isso lê todos os arquivos e refaz a miniatura, a cor média, os tons e a assinatura visual de cada um. Até lá, a mesma foto guardada antes e depois da atualização pode não aparecer em `repetidos`.

`copiar_o_dia` guarda o banco uma vez por dia e deixa as sete cópias mais novas. Só apaga cópias desta mesma biblioteca: se o banco recomeçou, as de antes ficam. Se as sete estiverem vazias, a última com conteúdo também fica. `copiar_tudo` faz uma biblioteca inteira em outra pasta e confere cada arquivo copiado. O banco só aparece no fim, então uma cópia interrompida não abre, e pedir de novo para a mesma pasta continua de onde parou.

`restaurar` volta a uma cópia inteira ou ao banco de um dia. Antes, guarda em `copias/` o banco atual e a pasta de cada app que vai trocar. `Copiado` conta os arquivos que faltavam e os que estavam alterados.

# Quando dá errado

Todo `Erro` escrito diz o que houve e o que fazer. Para mostrar em dois lugares, use `o_que_houve`, que devolve uma `String`, e `proximo_passo`, que devolve um texto fixo:

```
use rookery_store::Erro;

let erro = Erro::BibliotecaEmUso;
assert_eq!(erro.o_que_houve(), "outro programa está usando a biblioteca");
assert_eq!(erro.proximo_passo(), "feche os apps e tente de novo");
```
