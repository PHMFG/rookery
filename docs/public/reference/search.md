Os nomes e os tipos de `rookery::search`, tirados do código. O guia `search.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Achado {
    pub entrada: ItemEntry,
    pub semelhanca: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub escrito: String,
    pub dica: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Escrito {
    pub filtros: Vec<Filtro>,
    pub palavras: Vec<Rule>,
    pub frase: String,
    pub lugar: Place,
    pub avisos: Vec<Aviso>,
}
impl Escrito {
    pub fn so_filtros(&self) -> Query;
    pub fn com_palavras(&self) -> Query;
}

impl From<Erro> for Falta {}
#[derive(Debug)]
pub enum Falta {
    SemModelo,
    Parado(String),
    Biblioteca(Error),
}
impl From<Error> for Falta {}
impl fmt::Display for Falta {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtro {
    pub escrito: String,
    pub regras: Vec<Rule>,
}

pub trait Indice {
    fn procurar(&self, frase: &str, quantos: usize, entre: Option<&[ItemId]>) -> Result<Vec<Semelhante>, Falta>;
    fn parecidos(&self, com: &ParaLer, quantos: usize) -> Result<Vec<Semelhante>, Falta>;
    fn faltam(&self, itens: &[ItemId]) -> Result<Vec<ItemId>, Falta>;
    fn guardar(&self, novos: &[ParaLer]) -> Result<(), Falta>;
    fn esquecer(&self, itens: &[ItemId]) -> Result<(), Falta>;
    fn esquecer_descricao(&self, itens: &[ItemId]) -> Result<(), Falta>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leitura {
    Imagem(PathBuf),
    Texto {
        titulo: String,
        texto: String,
        arquivo: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modo {
    Texto,
    Significado,
    #[default]
    Tudo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Motivo {
    Nome,
    Etiqueta(String),
    Nota,
    Anotacao,
    Conteudo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParaLer {
    pub item: ItemId,
    pub leitura: Leitura,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pesquisa {
    pub modo: Modo,
    pub ordenacao: SortOrder,
    pub quantos: usize,
    pub parecido: f32,
    pub pouco_parecido: f32,
}
impl Default for Pesquisa {}

#[derive(Debug, Default)]
pub struct Resultado {
    pub achados: Vec<Achado>,
    pub menos_parecidos: Vec<Achado>,
    pub sem_significado: Option<Falta>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Semelhante {
    pub item: ItemId,
    pub semelhanca: f32,
}

pub fn ler(escrito: &str, pastas: &[Folder]) -> Result<Escrito, Error>;

pub fn parecidos(leitor: &Reader, indice: &impl Indice, item: ItemId, pesquisa: &Pesquisa) -> Result<Resultado, Falta>;

pub fn pesquisar(leitor: &Reader, indice: &impl Indice, escrito: &Escrito, pesquisa: &Pesquisa) -> Result<Resultado, Error>;

pub fn por_em_dia(leitor: &Reader, indice: &impl Indice, desde: Option<u64>) -> Result<u64, Falta>;

pub fn porque(ficha: &ItemDetails, escrito: &Escrito) -> Motivo;
```
