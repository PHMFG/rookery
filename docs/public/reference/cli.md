Os nomes e os tipos de `rookery::cli`, tirados do código. O guia `cli.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
pub struct Argumento {
    pub nome: &'static str,
    pub obrigatorio: bool,
    pub resumo: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codigo {
    Certo,
    ProblemasEncontrados,
    UsoErrado,
    BibliotecaNaoEncontrada,
    BibliotecaEmUso,
    AppAntigo,
    DiscoCheio,
    Arquivo,
    Banco,
    NaoExiste,
    Conflito,
}
impl Codigo {
    pub const fn numero(self) -> u8;
    pub const fn nome(self) -> &'static str;
    pub const fn quando(self) -> &'static str;
}

pub struct Comando {
    pub nome: &'static str,
    pub resumo: &'static str,
    pub argumentos: &'static [Argumento],
    pub opcoes: &'static [Opcao],
    pub exemplos: &'static [&'static str],
    pub fazer: fn(&Pedido) -> Result<Resposta, Falha>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Falha {
    pub codigo: Codigo,
    pub mensagem: String,
    pub proximo: String,
}
impl Falha {
    pub fn nova(codigo: Codigo, mensagem: impl Into<String>, proximo: impl Into<String>) -> Self;
}
impl From<Error> for Falha {}

pub struct Opcao {
    pub nome: &'static str,
    pub valor: Option<&'static str>,
    pub resumo: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedido { .. }
impl Pedido {
    pub fn argumento(&self, posicao: usize) -> Option<&str>;
    pub fn tem(&self, opcao: &str) -> bool;
    pub fn valor(&self, opcao: &str) -> Option<&str>;
    pub fn numero(&self, opcao: &str, padrao: usize) -> Result<usize, Falha>;
    pub fn efeito(&self) -> Effect;
    pub fn biblioteca(&self) -> Result<PathBuf, Falha>;
    pub fn progresso(&self, fazendo: &str) -> impl Fn(usize, usize) + Sync;
}

pub struct Programa {
    pub nome: &'static str,
    pub versao: &'static str,
    pub resumo: &'static str,
    pub comandos: &'static [Comando],
}
impl Programa {
    pub fn rodar(&self, escritos: impl IntoIterator<Item = String>) -> ExitCode;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resposta {
    pub dados: Value,
    pub texto: String,
    pub codigo: Codigo,
}
impl Resposta {
    pub fn certa(dados: Value, texto: impl Into<String>) -> Self;
    pub fn com_codigo(self, codigo: Codigo) -> Self;
}

pub fn contar(quantos: usize, um: &str, muitos: &str) -> String;

pub fn criar_amostra(pasta: &Path, autor: Author, itens: usize, progresso: &(dyn Fn(usize, usize) + Sync)) -> Result<Library, Error>;

pub fn escrever_bytes(bytes: u64) -> String;

pub fn escrever_numero(numero: impl TryInto<u64>) -> String;

pub fn tabela(linhas: &[(&str, String)]) -> String;
```
