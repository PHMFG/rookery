Os nomes e os tipos de `rookery::indexer`, tirados do código. O guia `indexer.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Achado {
    pub item: Identidade,
    pub semelhanca: f32,
}

pub struct Cliente { .. }
impl Cliente {
    pub fn novo(biblioteca: impl Into<PathBuf>, modelo: impl Into<PathBuf>) -> Self;
    pub fn com_programa(mut self, programa: impl Into<PathBuf>) -> Self;
    pub fn aquecer(&self) -> Result<(), Erro>;
    pub fn vetor_da_frase(&self, frase: &str) -> Result<Vetor, Erro>;
    pub fn vetor_do_conteudo(&self, conteudo: Conteudo) -> Result<Vetor, Erro>;
    pub fn vetor_guardado(&self, item: Identidade) -> Result<Option<Vetor>, Erro>;
    pub fn pesquisar(&self, frase: &str, quantos: usize, onde: Onde) -> Result<Vec<Achado>, Erro>;
    pub fn proximos(&self, vetor: Vetor, quantos: usize, onde: Onde) -> Result<Vec<Achado>, Erro>;
    pub fn indexar(&self, novos: &[Novo]) -> Result<(), Erro>;
    pub fn esquecer(&self, itens: &[Identidade]) -> Result<(), Erro>;
    pub fn esquecer_descricao(&self, itens: &[Identidade]) -> Result<(), Erro>;
    pub fn faltam(&self, itens: &[Identidade]) -> Result<Vec<Identidade>, Erro>;
    pub fn situacao(&self) -> Result<Situacao, Erro>;
    pub fn conferir_modelo(&self) -> Result<(), Erro>;
    pub const fn com_descanso(mut self, descanso: Duration) -> Self;
    pub const fn com_prazo(mut self, prazo: Duration) -> Self;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conteudo {
    Imagem(PathBuf),
    Texto {
        titulo: Option<String>,
        texto: String,
    },
    Documento {
        titulo: Option<String>,
        texto: String,
        arquivo: PathBuf,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Danificado {
    pub item: Identidade,
    pub motivo: String,
}

#[derive(Debug)]
pub enum Erro {
    Programa(Falha),
    Prazo,
    Parou(String),
    Arquivo { caminho: PathBuf, causa: io::Error },
    Conversa(io::Error),
}
impl fmt::Display for Erro {}

impl From<rusqlite::Error> for Falha {}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Falha {
    SemModelo,
    Modelo(String),
    Ilegivel(String),
    Banco(String),
    Pedido(String),
    Versao { programa: u32 },
}
impl fmt::Display for Falha {}
impl From<Error> for Falha {}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Identidade([u8; 16]);
impl Identidade {
    pub const fn bytes(self) -> [u8; 16];
}
impl From<[u8; 16]> for Identidade {}
impl fmt::Display for Identidade {}

pub struct Imagem { .. }
impl Imagem {
    pub fn abrir(caminho: &Path) -> Result<Self, Falha>;
    pub fn cores(&self) -> &[u8];
}

pub trait Leitor {
    fn ler_frase(&self, frase: &str) -> Result<Vetor, Falha>;
    fn ler_texto(&self, titulo: Option<&str>, texto: &str, pausa: &mut dyn FnMut()) -> Result<Vetor, Falha>;
    fn ler_imagem(&self, imagem: &Imagem, pausa: &mut dyn FnMut()) -> Result<Vetor, Falha>;
}

pub struct Modelo { .. }
impl Modelo {
    pub fn abrir(pasta: &Path) -> std::result::Result<Self, Falha>;
    pub fn sem_centros(pasta: &Path) -> std::result::Result<Self, Falha>;
}

pub const NUMEROS: usize = 768;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Novo {
    pub item: Identidade,
    pub conteudo: Conteudo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Onde {
    EmTudo,
    Entre(Vec<Identidade>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Situacao {
    pub prontos: usize,
    pub na_fila: usize,
    pub danificados: Vec<Danificado>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Vetor(Box<[i8; NUMEROS]>);
impl Vetor {
    pub fn novo(numeros: &[f32]) -> Option<Self>;
    pub fn semelhanca(&self, outro: &Self) -> f32;
    pub fn unitario(&self) -> impl Iterator<Item = f32>;
}

pub fn conferir_modelo(pasta: &Path) -> Result<(), Falha>;

pub fn programa(abrir: fn(&Path) -> Result<Box<dyn Leitor>, Falha>) -> ExitCode;
```
