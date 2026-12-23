Os nomes e os tipos de `rookery::update`, tirados do código. O guia `update.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Copy, Debug)]
pub struct Ajustes<'a> {
    pub endereco: &'a str,
    pub versao: &'a str,
    pub chave: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Andamento {
    Baixando { recebidos: u64, total: u64 },
    Extraindo,
    Conferindo,
    Gravando,
}

#[derive(Clone, Debug)]
pub struct Atualizador { .. }
impl Atualizador {
    pub fn novo(ajustes: &Ajustes<'_>, estado: impl Into<PathBuf>) -> Result<Self, Erro>;
    pub fn do_app(app: &Path, ajustes: &Ajustes<'_>, estado: impl Into<PathBuf>) -> Result<Self, Erro>;
    pub fn procurar(&self, ocasiao: Ocasiao, agora: SystemTime) -> Result<Procura, Erro>;
    pub fn adiar(&self, agora: SystemTime) -> Result<(), Erro>;
    pub fn baixar(&self, novidade: &Novidade, mut acompanhar: impl FnMut(Andamento) -> ControlFlow<()>) -> Result<Pronta, Erro>;
    pub fn limpar_sobras(&self) -> Result<(), Erro>;
    pub fn receber_texto(&self) -> Result<Option<String>, Erro>;
}

#[derive(Debug)]
pub enum Erro {
    EnderecoInvalido(String),
    VersaoInvalida(String),
    ChaveInvalida,
    ForaDeUmApp,
    PastaProvisoria,
    AppMudouDeLugar,
    EmAndamento,
    Cancelada,
    SemResposta(String),
    Recusado {
        codigo: u16,
    },
    RespostaGrande {
        limite: u64,
    },
    AnuncioIlegivel(String),
    AssinaturaInvalida,
    VersaoDiferente {
        esperada: Version,
        recebida: Version,
    },
    DownloadCortado {
        recebidos: u64,
        esperados: u64,
    },
    PacoteAdulterado,
    PacoteInvalido(String),
    OutroApp {
        esperado: String,
        recebido: String,
    },
    OutroDesenvolvedor(String),
    SeloQuebrado(String),
    DiscoSemTroca,
    NaoReabriu(Box<Erro>),
    Programa {
        nome: &'static str,
        causa: String,
    },
    Arquivo {
        caminho: PathBuf,
        causa: io::Error,
    },
}
impl Erro {
    pub fn o_que_fazer(&self) -> &'static str;
}
impl fmt::Display for Erro {}

pub const NOME_DA_ASSINATURA: &str = "atualizacao.json.minisig";

pub const NOME_DO_ANUNCIO: &str = "atualizacao.json";

#[derive(Clone, Debug)]
pub struct Novidade { .. }
impl Novidade {
    pub fn versao(&self) -> String;
    pub fn novidades(&self) -> &str;
    pub const fn tamanho(&self) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ocasiao {
    AoAbrir,
    DeRotina,
}

#[derive(Clone, Debug)]
pub enum Procura {
    Nova(Box<Novidade>),
    EmDia,
    Adiada,
    CedoDemais,
    SemResposta,
}

#[derive(Debug)]
pub struct Pronta { .. }
impl Pronta {
    pub fn trocar(self) -> Result<Trocada, Erro>;
}

#[derive(Debug)]
pub struct Trocada { .. }
impl Trocada {
    pub fn reabrir(self, texto: &str) -> Result<(), Erro>;
}

pub fn descrever(pacote: &Path, novidades: &str) -> Result<String, Erro>;

pub fn empacotar(app: &Path, pacote: &Path) -> Result<(), Erro>;
```
