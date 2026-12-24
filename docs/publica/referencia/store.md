Os nomes e os tipos de `rookery::store`, tirados do código. O guia `store.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Guardou,
    FoiParaLixeira,
    Voltou,
    Mudou,
    Organizou,
    Apagou,
    Trocou,
    Restaurou,
}

pub struct Ajustes { .. }
impl Ajustes {
    pub fn do_usuario() -> Option<Self>;
    pub fn em(pasta: impl Into<PathBuf>) -> Self;
    pub fn biblioteca(&self) -> Option<Endereco>;
    pub fn lembrar(&self, biblioteca: BibliotecaId, caminho: &Path) -> Result<(), Erro>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anotacao {
    pub id: AnotacaoId,
    pub ponto: Ponto,
    pub texto: String,
    pub criada_em: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AnotacaoId(Uuid);
impl AnotacaoId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for AnotacaoId {}
impl FromStr for AnotacaoId {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Autor { .. }
impl Autor {
    pub fn tela(app: impl Into<String>) -> Self;
    pub fn terminal(app: impl Into<String>) -> Self;
    pub fn manutencao(app: impl Into<String>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Avaliacao(u8);
impl TryFrom<u8> for Avaliacao {}
impl Avaliacao {
    pub const NENHUMA: Self = Self(0);
    pub const MAIOR: Self = Self(5);
    pub const fn nova(estrelas: u8) -> Option<Self>;
    pub const fn estrelas(self) -> u8;
}

impl Biblioteca {
    pub fn criar_anotacao(&mut self, item: ItemId, ponto: Ponto, texto: &str) -> Result<AnotacaoId, Erro>;
    pub fn mudar_anotacao(&mut self, anotacao: AnotacaoId, texto: &str) -> Result<(), Erro>;
    pub fn mover_anotacao(&mut self, anotacao: AnotacaoId, ponto: Ponto) -> Result<(), Erro>;
    pub fn apagar_anotacao(&mut self, anotacao: AnotacaoId) -> Result<(), Erro>;
}
pub struct Biblioteca { .. }
impl Biblioteca {
    pub fn abrir(pasta: impl Into<PathBuf>, autor: Autor) -> Result<Self, Erro>;
    pub fn abrir_ou_criar(pasta: impl Into<PathBuf>, autor: Autor) -> Result<Self, Erro>;
    pub fn pasta(&self) -> &Path;
    pub fn leitor(&self) -> Result<Leitor, Erro>;
    pub fn preparar(pasta: &Path, origem: &Path) -> Result<Preparado, Erro>;
    pub fn guardar(&mut self, origem: &Path) -> Result<Guardado, Erro>;
    pub fn registrar<'a>(&mut self, preparados: impl IntoIterator<Item = &'a Preparado>) -> Result<Vec<Guardado>, Erro>;
    pub fn mandar_para_lixeira(&mut self, itens: &[ItemId]) -> Result<(), Erro>;
    pub fn trazer_da_lixeira(&mut self, itens: &[ItemId]) -> Result<(), Erro>;
    pub fn original(&self, item: ItemId) -> Result<PathBuf, Erro>;
    pub const fn id(&self) -> BibliotecaId;
}
impl Biblioteca {
    pub fn copiar_o_dia(&self) -> Result<Option<PathBuf>, Erro>;
    pub fn copiar_tudo(&self, destino: &Path, progresso: Progresso<'_>) -> Result<Copiado, Erro>;
}
impl Biblioteca {
    pub fn guardar_dado(&mut self, chave: &str, valor: &[u8]) -> Result<(), Erro>;
    pub fn apagar_dado(&mut self, chave: &str) -> Result<(), Erro>;
    pub fn dizer_usos(&mut self, documento: &str, itens: &[ItemId]) -> Result<(), Erro>;
    pub fn pasta_do_app(&self) -> Result<PathBuf, Erro>;
}
impl Biblioteca {
    pub fn com_efeito(mut self, efeito: Efeito) -> Self;
}
impl Biblioteca {
    pub fn esvaziar_lixeira(&mut self, prazo: Duration) -> Result<Limpeza, Erro>;
}
impl Biblioteca {
    pub fn renomear(&mut self, item: ItemId, nome: &str) -> Result<(), Erro>;
    pub fn renomear_varios(&mut self, nomes: &[(ItemId, impl AsRef<str>)]) -> Result<(), Erro>;
    pub fn anotar(&mut self, item: ItemId, nota: &str) -> Result<(), Erro>;
    pub fn avaliar(&mut self, itens: &[ItemId], avaliacao: Avaliacao) -> Result<(), Erro>;
    pub fn dizer_de_onde_veio(&mut self, item: ItemId, endereco: &str) -> Result<(), Erro>;
    pub fn trocar_conteudo(&mut self, item: ItemId, novo: &Preparado) -> Result<(), Erro>;
    pub fn etiquetar(&mut self, itens: &[ItemId], etiquetas: &[&str]) -> Result<(), Erro>;
    pub fn tirar_etiqueta(&mut self, itens: &[ItemId], etiqueta: &str) -> Result<(), Erro>;
    pub fn renomear_etiqueta(&mut self, antiga: &str, nova: &str) -> Result<(), Erro>;
    pub fn criar_pasta(&mut self, nome: &str, mae: Option<PastaId>) -> Result<PastaId, Erro>;
    pub fn renomear_pasta(&mut self, pasta: PastaId, nome: &str) -> Result<(), Erro>;
    pub fn mover_pasta(&mut self, pasta: PastaId, mae: Option<PastaId>) -> Result<(), Erro>;
    pub fn apagar_pasta(&mut self, pasta: PastaId) -> Result<(), Erro>;
    pub fn trazer_pasta(&mut self, pasta: PastaId) -> Result<(), Erro>;
    pub fn por_na_pasta(&mut self, itens: &[ItemId], pasta: PastaId) -> Result<(), Erro>;
    pub fn tirar_da_pasta(&mut self, itens: &[ItemId], pasta: PastaId) -> Result<(), Erro>;
    pub fn salvar_consulta(&mut self, nome: &str, consulta: &Consulta) -> Result<ConsultaId, Erro>;
    pub fn apagar_consulta(&mut self, consulta: ConsultaId) -> Result<(), Erro>;
}
impl Biblioteca {
    pub fn refazer_miniaturas(&mut self, quais: Quais, progresso: Progresso<'_>) -> Result<usize, Erro>;
    pub fn refazer_busca(&mut self) -> Result<usize, Erro>;
}
impl Biblioteca {
    pub fn preparar_repetidos(&mut self, progresso: Progresso<'_>) -> Result<usize, Erro>;
    pub fn juntar(&mut self, fica: ItemId, repetidos: &[ItemId]) -> Result<(), Erro>;
}
impl Biblioteca {
    pub fn desfazer(&mut self) -> Result<Gesto, Erro>;
    pub fn refazer(&mut self) -> Result<Gesto, Erro>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BibliotecaId(Uuid);
impl BibliotecaId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for BibliotecaId {}
impl FromStr for BibliotecaId {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conserto {
    pub exame: Exame,
    pub copia: Option<PathBuf>,
    pub volta: Option<Volta>,
    pub miniaturas_de_lado: Option<PathBuf>,
    pub miniaturas_salvas: Option<MiniaturasSalvas>,
    pub ficaram: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consulta {
    pub regras: Vec<Regra>,
    pub juncao: Juncao,
    pub lugar: Lugar,
    pub ordenacao: Ordenacao,
}
impl Consulta {
    pub fn com(mut self, regra: Regra) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConsultaId(Uuid);
impl ConsultaId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for ConsultaId {}
impl FromStr for ConsultaId {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsultaSalva {
    pub id: ConsultaId,
    pub nome: String,
    pub consulta: Consulta,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopiaDoBanco {
    pub caminho: PathBuf,
    pub feita_em: i64,
    pub itens: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copiado {
    pub originais: usize,
    pub bytes: u64,
    pub faltando: usize,
    pub alterados: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Efeito {
    #[default]
    Gravar,
    Simular,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endereco {
    pub biblioteca: BibliotecaId,
    pub caminho: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub ordem: Ordem,
    pub largura: u16,
    pub altura: u16,
    pub cor: [u8; 3],
    pub tipo: Tipo,
    pub situacao: Situacao,
}

#[derive(Debug)]
pub enum Erro {
    Banco(rusqlite::Error),
    Arquivo { caminho: PathBuf, causa: io::Error },
    AppAntigo { biblioteca: u32, app: u32 },
    FormatoAntigo { biblioteca: u32 },
    BibliotecaNaoEncontrada { caminho: PathBuf },
    BancoPerdido { caminho: PathBuf },
    CopiaDentroDaBiblioteca,
    CopiaIlegivel { caminho: PathBuf },
    PastaOcupada { caminho: PathBuf },
    BibliotecaEmUso,
    DiscoCheio { faltam: u64 },
    OriginalSumiu,
    ItemInexistente,
    PastaInexistente,
    EtiquetaInexistente,
    AnotacaoInexistente,
    PastaDentroDela,
    NomeVazio,
    AnotacaoVazia,
    MudouDepois,
    NadaParaDesfazer,
    ConsultaIlegivel(serde_json::Error),
}
impl From<rusqlite::Error> for Erro {}
impl Erro {
    pub fn o_que_houve(&self) -> String;
    pub const fn proximo_passo(&self) -> &'static str;
}
impl fmt::Display for Erro {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Etiqueta {
    pub id: EtiquetaId,
    pub nome: String,
    pub itens: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EtiquetaId(Uuid);
impl EtiquetaId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for EtiquetaId {}
impl FromStr for EtiquetaId {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exame {
    pub problemas: Vec<Problema>,
    pub itens: usize,
    pub originais: usize,
    pub bytes: u64,
}
impl Exame {
    pub const fn tudo_bem(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ficha {
    pub id: ItemId,
    pub ordem: Ordem,
    pub nome: String,
    pub nota: String,
    pub avaliacao: Avaliacao,
    pub endereco: String,
    pub tipo: Tipo,
    pub formato: String,
    pub situacao: Situacao,
    pub bytes: u64,
    pub largura: u32,
    pub altura: u32,
    pub cores: Vec<Tom>,
    pub guardado_em: i64,
    pub guardado_por: String,
    pub lixeira_em: Option<i64>,
    pub original: PathBuf,
    pub etiquetas: Vec<String>,
    pub pastas: Vec<PastaId>,
    pub usos: Vec<Referencia>,
    pub anotacoes: Vec<Anotacao>,
    pub versoes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formato {
    pub atual: u32,
    pub minimo: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesto {
    Guardar,
    MandarParaLixeira,
    TrazerDaLixeira,
    Renomear,
    Anotar,
    Avaliar,
    TrocarConteudo,
    Etiquetar,
    TirarEtiqueta,
    RenomearEtiqueta,
    CriarPasta,
    MudarPasta,
    ApagarPasta,
    TrazerPasta,
    PorNaPasta,
    TirarDaPasta,
    SalvarConsulta,
    ApagarConsulta,
    Consertar,
    Juntar,
    CriarAnotacao,
    MudarAnotacao,
    ApagarAnotacao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guardado {
    Novo(ItemId),
    Repetido(ItemId),
}
impl Guardado {
    pub const fn item(self) -> ItemId;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Impressao([u8; 32]);
impl fmt::Display for Impressao {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(Uuid);
impl ItemId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for ItemId {}
impl FromStr for ItemId {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Juncao {
    #[default]
    Todas,
    Qualquer,
}

pub const LADO_DA_MINIATURA: u32 = 256;

impl Leitor {
    pub fn anotacoes(&self, item: ItemId) -> Result<Vec<Anotacao>, Erro>;
}
impl Leitor {
    pub fn copia_de_outra_biblioteca(&self) -> Result<Option<CopiaDoBanco>, Erro>;
}
pub struct Leitor { .. }
impl Leitor {
    pub fn abrir(pasta: impl Into<PathBuf>) -> Result<Self, Erro>;
    pub fn pasta(&self) -> &Path;
    pub fn id(&self) -> Result<BibliotecaId, Erro>;
    pub fn vigia(&self) -> Result<Vigia, Erro>;
    pub fn quantos(&self) -> Result<usize, Erro>;
    pub fn contar(&self, consulta: &Consulta) -> Result<usize, Erro>;
    pub fn procurar(&self, consulta: &Consulta) -> Result<Vec<Entrada>, Erro>;
    pub fn percorrer(&self, consulta: &Consulta, receber: impl FnMut(Entrada)) -> Result<(), Erro>;
    pub fn identificadores(&self, consulta: &Consulta) -> Result<Vec<ItemId>, Erro>;
    pub fn entrada(&self, item: ItemId) -> Result<Option<Entrada>, Erro>;
    pub fn entradas_de(&self, itens: &[ItemId]) -> Result<Vec<(ItemId, Entrada)>, Erro>;
    pub fn miniatura(&self, ordem: Ordem) -> Result<Option<Vec<u8>>, Erro>;
    pub fn identificador(&self, ordem: Ordem) -> Result<ItemId, Erro>;
    pub fn original(&self, item: ItemId) -> Result<PathBuf, Erro>;
    pub fn ficha(&self, item: ItemId) -> Result<Ficha, Erro>;
    pub fn usos(&self, item: ItemId) -> Result<Vec<Referencia>, Erro>;
    pub fn pastas(&self) -> Result<Vec<Pasta>, Erro>;
    pub fn achar_pasta(&self, nome: &str, mae: Option<PastaId>) -> Result<Option<PastaId>, Erro>;
    pub fn etiquetas(&self) -> Result<Vec<Etiqueta>, Erro>;
    pub fn consultas_salvas(&self) -> Result<Vec<ConsultaSalva>, Erro>;
    pub fn dado(&self, app: &str, chave: &str) -> Result<Option<Vec<u8>>, Erro>;
    pub fn historico(&self, limite: usize) -> Result<Vec<Operacao>, Erro>;
    pub fn mudancas_desde(&self, numero: u64) -> Result<Vec<Mudanca>, Erro>;
    pub fn ultima_mudanca(&self) -> Result<u64, Erro>;
}
impl Leitor {
    pub fn nomes(&self, itens: impl IntoIterator<Item = Ordem>) -> Result<Nomes, Erro>;
    pub fn procurar_com_nomes(&self, consulta: &Consulta) -> Result<(Vec<Entrada>, Nomes), Erro>;
}
impl Leitor {
    pub fn repetidos(&self) -> Result<Vec<Repetidos>, Erro>;
}
impl Leitor {
    pub fn resumo(&self) -> Result<Resumo, Erro>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limpeza {
    pub itens: usize,
    pub em_uso: usize,
    pub originais: usize,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lugar {
    #[default]
    Biblioteca,
    Lixeira,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MiniaturasSalvas {
    pub pasta: PathBuf,
    pub quantas: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mudanca {
    pub numero: u64,
    pub item: Option<ItemId>,
    pub acao: Acao,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nomes { .. }
impl Nomes {
    pub fn quantos(&self) -> usize;
    pub fn nome(&self, indice: usize) -> &str;
    pub fn formato(&self, indice: usize) -> &str;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operacao {
    pub numero: u64,
    pub app: String,
    pub porta: Porta,
    pub gesto: Gesto,
    pub em: i64,
    pub desfeita: bool,
    pub itens: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ordem(u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ordenacao {
    #[default]
    MaisNovos,
    MaisAntigos,
    Nome,
    Maiores,
    MelhorAvaliados,
}

pub const PRAZO_DA_LIXEIRA: Duration = Duration::from_secs(30 * 24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pasta {
    pub id: PastaId,
    pub mae: Option<PastaId>,
    pub nome: String,
    pub itens: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PastaId(Uuid);
impl PastaId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn dos_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for PastaId {}
impl FromStr for PastaId {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Periodo {
    pub inicio: i64,
    pub fim: i64,
}
impl Periodo {
    pub fn ler(escrito: &str) -> Result<Option<Self>, Erro>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ponto { .. }
impl Ponto {
    pub fn novo(x: f32, y: f32) -> Option<Self>;
    pub fn x(self) -> f32;
    pub fn y(self) -> f32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Porta {
    Tela,
    Terminal,
    Manutencao,
}

#[derive(Debug)]
pub struct Preparado { .. }
impl Preparado {
    pub const fn tem_miniatura(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problema {
    BancoDanificado,
    RecomecouVazia {
        copia: CopiaDoBanco,
    },
    FormatoAntigo {
        versao: u32,
    },
    OriginalSumiu {
        impressao: Impressao,
        itens: usize,
        marcado: bool,
    },
    OriginalAlterado {
        impressao: Impressao,
        itens: usize,
        marcado: bool,
    },
    OriginalVoltou {
        impressao: Impressao,
    },
    ArquivoSemRegistro {
        caminho: PathBuf,
        bytes: u64,
    },
    EntradaAbandonada {
        caminho: PathBuf,
    },
    MiniaturasDanificadas,
    MiniaturaFaltando {
        impressao: Impressao,
    },
    MiniaturaSolta {
        impressao: Impressao,
    },
    BuscaDesatualizada,
}
impl Problema {
    pub const fn tem_conserto(&self) -> bool;
}

pub type Progresso<'a> = &'a (dyn Fn(usize, usize) + Sync);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quais {
    Faltando,
    Todas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Referencia {
    pub app: String,
    pub documento: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Regra {
    Texto(String),
    Frase(String),
    Tipo(Tipo),
    Formato(String),
    Etiqueta(String),
    EtiquetaSemAcento(String),
    SemEtiqueta,
    Pasta(PastaId),
    SemPasta,
    AvaliacaoMinima(Avaliacao),
    PertoDaCor([u8; 3]),
    BytesDesde(u64),
    BytesAte(u64),
    GuardadoDesde(i64),
    GuardadoAte(i64),
    Nao(Box<Regra>),
    Todas(Vec<Regra>),
    Alguma(Vec<Regra>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeticao {
    Iguais,
    Parecidos,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repetidos {
    pub repeticao: Repeticao,
    pub itens: Vec<Entrada>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resumo {
    pub formato: Formato,
    pub itens: usize,
    pub na_lixeira: usize,
    pub pastas: usize,
    pub etiquetas: usize,
    pub originais: usize,
    pub bytes: u64,
    pub bytes_do_banco: u64,
    pub bytes_das_miniaturas: u64,
    pub por_tipo: Vec<(Tipo, usize)>,
    pub apps: Vec<Visita>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rigor {
    Rapido,
    Completo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Situacao {
    Inteiro,
    SemPrevia,
    Danificado,
    Sumiu,
    Alterado,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tipo {
    Outro,
    Imagem,
    Video,
    Audio,
    Fonte,
    Modelo3d,
    Documento,
}
impl Tipo {
    pub fn da_extensao(extensao: &str) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tom {
    pub cor: [u8; 3],
    pub parte: u16,
}

pub struct Vigia { .. }
impl Vigia {
    pub fn esperar(&mut self, limite: Duration) -> Result<bool, Erro>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visita {
    pub app: String,
    pub formato: u32,
    pub visto_em: i64,
    pub consegue_abrir: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Volta {
    Copia(CopiaDoBanco),
    CopiaVazia(PathBuf),
    BancoNovo,
}

pub fn consertar(pasta: &Path, autor: Autor, efeito: Efeito, progresso: Progresso<'_>) -> Result<Conserto, Erro>;

pub fn dia_escrito(milissegundos: i64) -> Result<String, Erro>;

pub fn em_paralelo<T: Sync, R: Send>(lista: &[T], progresso: Progresso<'_>, fazer: impl Fn(&T) -> R + Sync) -> Vec<R>;

pub fn em_uso(pasta: &Path) -> bool;

pub fn examinar(pasta: &Path, rigor: Rigor, progresso: Progresso<'_>) -> Result<Exame, Erro>;

pub fn restaurar(pasta: &Path, copia: &Path, efeito: Efeito, progresso: Progresso<'_>) -> Result<Copiado, Erro>;

pub fn simplificar(texto: &str) -> String;
```
