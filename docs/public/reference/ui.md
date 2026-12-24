Os nomes e os tipos de `rookery::ui`, tirados do código. O guia `ui.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(IntoElement)]
pub struct Abas { .. }
impl Abas {
    pub fn novas(id: impl Into<ElementId>, nome: impl Into<SharedString>, escolhida: usize) -> Self;
    pub fn aba(mut self, nome: impl Into<SharedString>) -> Self;
    pub fn ao_escolher(mut self, acao: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct Abertura { .. }
impl Abertura {
    pub fn nova(id: impl Into<ElementId>, desenho: impl IntoElement, frase: impl Into<SharedString>) -> Self;
    pub fn cabeca(mut self, lado: Lado) -> Self;
}

pub trait Acervo: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn quadro(&self, indice: usize) -> Quadro;
    fn miniatura(&self, indice: usize) -> Option<Vec<u8>>;
    fn nome(&self, indice: usize) -> String { .. }
    fn formato(&self, _indice: usize) -> String { .. }
    fn selo(&self, _indice: usize) -> Option<String> { .. }
    fn dado(&self, _indice: usize, _coluna: usize) -> String { .. }
}

#[derive(IntoElement)]
pub struct AmostraDeCor { .. }
impl AmostraDeCor {
    pub fn nova(id: impl Into<ElementId>, cor: Color) -> Self;
}

#[derive(IntoElement)]
pub struct Arco { .. }
impl Arco {
    pub fn novo(id: impl Into<ElementId>, faixas: [Color; FAIXAS]) -> Self;
}

#[derive(IntoElement)]
pub struct AreaDeSoltar { .. }
impl AreaDeSoltar {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>) -> Self;
    pub fn aceitar(mut self, aceita: impl Fn(&[PathBuf]) -> bool + 'static) -> Self;
    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self;
}

pub struct AreaDeTexto { .. }
impl EventEmitter<EventoDoCampo> for AreaDeTexto {}
impl Focusable for AreaDeTexto {}
impl AreaDeTexto {
    pub fn nova(nome: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn linhas(mut self, minimo: usize, maximo: usize) -> Self;
    pub fn exemplo(self, exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn com_texto(self, texto: &str, cx: &mut Context<Self>) -> Self;
    pub fn texto<'a>(&self, cx: &'a App) -> &'a str;
    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>);
    pub fn escolher_tudo(&mut self, janela: &Window, cx: &mut Context<Self>);
    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>);
    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn ativar(&mut self, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aspecto {
    #[default]
    DoSistema,
    Claro,
    Escuro,
}

#[derive(Clone)]
pub struct Aviso { .. }
impl Aviso {
    pub fn novo(frase: impl Into<SharedString>) -> Self;
    pub fn erro(frase: impl Into<SharedString>) -> Self;
    pub fn andamento(frase: impl Into<SharedString>, fracao: f32) -> Self;
    pub fn oferecer(mut self, rotulo: impl Into<SharedString>, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

pub struct Avisos { .. }
impl Avisos {
    pub fn novos(cx: &mut Context<Self>) -> Self;
    pub fn aberto(&self) -> bool;
    pub fn mostrar(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>);
    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>);
}

#[derive(IntoElement)]
pub struct BarraDeRolagem { .. }
impl BarraDeRolagem {
    pub fn nova(id: impl Into<ElementId>, rolagem: Rolagem) -> Self;
    pub fn da_alca(id: impl Into<ElementId>, alca: &ScrollHandle) -> Self;
    pub fn ao_rolar(mut self, acao: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct Botao { .. }
impl Botao {
    pub fn novo(id: impl Into<ElementId>, rotulo: impl Into<SharedString>) -> Self;
    pub fn destaque(mut self, destaque: Destaque) -> Self;
    pub fn tamanho(mut self, tamanho: Tamanho) -> Self;
    pub fn icone(mut self, icone: Icone) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn foco(mut self, foco: &FocusHandle) -> Self;
    pub fn ao_clicar(mut self, acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct BotaoDeIcone { .. }
impl BotaoDeIcone {
    pub fn novo(id: impl Into<ElementId>, icone: Icone, nome: impl Into<SharedString>) -> Self;
    pub fn onde(mut self, onde: Onde) -> Self;
    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self;
    pub fn estado(mut self, estado: Estado) -> Self;
    pub fn brilhar(mut self) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_clicar(mut self, acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
}

pub struct Busca { .. }
impl EventEmitter<Procurou> for Busca {}
impl Focusable for Busca {}
impl Busca {
    pub fn nova(exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn texto<'a>(&self, cx: &'a App) -> &'a str;
    pub fn modo(&self) -> ModoDeBusca;
    pub fn chamar(&mut self, janela: &mut Window, cx: &mut Context<Self>);
}

pub struct Campo { .. }
impl EventEmitter<EventoDoCampo> for Campo {}
impl Focusable for Campo {}
impl Campo {
    pub fn novo(nome: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn exemplo(self, exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn com_texto(self, texto: &str, cx: &mut Context<Self>) -> Self;
    pub fn texto<'a>(&self, cx: &'a App) -> &'a str;
    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>);
    pub fn escolher_tudo(&mut self, janela: &Window, cx: &mut Context<Self>);
    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>);
    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn ativar(&mut self, cx: &mut Context<Self>);
}

pub struct CampoComSugestoes<C> { .. }
impl<C: Clone + PartialEq + 'static> EventEmitter<EventoDasSugestoes<C>> for CampoComSugestoes<C> {}
impl<C: 'static> Focusable for CampoComSugestoes<C> {}
impl<C: Clone + PartialEq + 'static> CampoComSugestoes<C> {
    pub fn novo(nome: impl Into<SharedString>, janela: &mut Window, cx: &mut Context<Self>) -> Self;
    pub fn exemplo(self, exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn com_texto(mut self, texto: &str, cx: &mut Context<Self>) -> Self;
    pub fn texto<'a>(&self, cx: &'a App) -> &'a str;
    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>);
    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>);
    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn ativar(&mut self, cx: &mut Context<Self>);
    pub fn sugerir(&mut self, pedido: &Pedido, opcoes: impl IntoIterator<Item = Sugestao<C>>, cx: &mut Context<Self>);
}

pub struct CampoNumerico { .. }
impl EventEmitter<TrocouNumero> for CampoNumerico {}
impl Focusable for CampoNumerico {}
impl CampoNumerico {
    pub fn novo(nome: impl Into<SharedString>, numero: i64, limites: RangeInclusive<i64>, janela: &mut Window, cx: &mut Context<Self>) -> Self;
    pub fn numero(&self) -> i64;
    pub fn trocar_numero(&mut self, numero: i64, cx: &mut Context<Self>);
}

#[derive(IntoElement)]
pub struct Canto { .. }
impl Canto {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, som: Som, volumes: impl IntoIterator<Item = f32>) -> Self;
    pub fn tempo(mut self, tempo: impl Into<SharedString>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carga {
    Esperando,
    Pronta,
}

#[derive(IntoElement)]
pub struct CartaoDeItem { .. }
impl CartaoDeItem {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, formato: impl Into<SharedString>, foto: impl IntoElement) -> Self;
    pub fn selo(mut self, selo: impl Into<SharedString>) -> Self;
    pub fn estado(mut self, estado: Estado) -> Self;
    pub fn acao(mut self, botao: impl IntoElement) -> Self;
    pub fn ao_escolher(mut self, acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn ao_abrir(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct CartaoEmEspera { .. }
impl CartaoEmEspera {
    pub fn novo(id: impl Into<ElementId>, altura: f32) -> Self;
    pub fn dizer(mut self, frase: impl Into<SharedString>) -> Self;
}

#[derive(IntoElement)]
pub struct Chao { .. }
impl Chao {
    pub fn novo(tom: fn(&Theme) -> Color) -> Self;
    pub fn raio(mut self, raio: f32) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chave {
    Desligada,
    Ligada,
}
impl Chave {
    pub fn outra(self) -> Self;
}

#[derive(IntoElement)]
pub struct Chegada { .. }
impl Chegada {
    pub fn nova(id: impl Into<ElementId>, cor: Color, carga: Carga, foto: impl IntoElement) -> Self;
    pub fn ordem(mut self, ordem: usize) -> Self;
    pub fn raio(mut self, raio: f32) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coluna {
    #[default]
    Aberta,
    Recolhida,
}
impl Coluna {
    pub fn outra(self) -> Self;
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColunaDaLista { .. }
impl ColunaDaLista {
    pub fn nova(nome: impl Into<SharedString>, largura: f32) -> Self;
    pub fn numero(mut self) -> Self;
}

#[derive(IntoElement)]
pub struct ComMenu { .. }
impl ComMenu {
    pub fn novo(gatilho: impl IntoElement, menu: &Entity<Menu>) -> Self;
}

pub trait ComTema {
    fn tema(&self) -> Theme;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contagem {
    pub visiveis: usize,
    pub visiveis_prontas: usize,
    pub na_memoria: usize,
}

#[derive(IntoElement)]
pub struct Deslizante { .. }
impl Deslizante {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, valor: f32, faixa: RangeInclusive<f32>) -> Self;
    pub fn passo(mut self, passo: f32) -> Self;
    pub fn dizer(mut self, dizer: impl Fn(f32) -> String + 'static) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_mudar(mut self, acao: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destaque {
    Primario,
    Secundario,
    Fantasma,
}

pub struct Dialogo { .. }
impl EventEmitter<Resposta> for Dialogo {}
impl Focusable for Dialogo {}
impl Dialogo {
    pub fn novo(pergunta: impl Into<SharedString>, frase: impl Into<SharedString>, confirmar: impl Into<SharedString>, cx: &mut Context<Self>) -> Self;
    pub fn natureza(mut self, natureza: Natureza) -> Self;
    pub fn conteudo(mut self, conteudo: impl Into<AnyView>, primeiro_campo: Option<FocusHandle>) -> Self;
    pub fn aberto(&self) -> bool;
    pub fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>);
    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dica { .. }
impl Dica {
    pub fn nova(nome: impl Into<SharedString>) -> Self;
    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self;
    pub fn ao_passar(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static;
    pub fn espera(cx: &App) -> Duration;
}

#[derive(Debug)]
pub struct Disposicao { .. }
impl Disposicao {
    pub fn calcular(alturas_por_largura: impl ExactSizeIterator<Item = f32>, largura: f32, coluna_minima: f32, vao: f32) -> Self;
    pub fn altura(&self) -> f64;
    pub fn na_faixa(&self, faixa: Range<f64>) -> impl Iterator<Item = Lugar> + '_;
}

#[derive(IntoElement)]
pub struct Divisor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dobra {
    Aberta,
    Fechada,
}
impl Dobra {
    pub fn outra(self) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eixo {
    Deitado,
    EmPe,
}

#[derive(Clone)]
pub enum Entrada {
    Item(ItemDeMenu),
    Grupo(SharedString),
    Divisor,
}
impl From<ItemDeMenu> for Entrada {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escolheu(pub usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Estado {
    #[default]
    Comum,
    Ativo,
}
impl From<bool> for Estado {}

#[derive(IntoElement)]
pub struct Etiqueta { .. }
impl Etiqueta {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>) -> Self;
    pub fn estado(mut self, estado: Estado) -> Self;
    pub fn ao_clicar(mut self, acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn ao_remover(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventoDasSugestoes<C> {
    Mudou(Pedido),
    Escolheu(C),
    Confirmou(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoDoCampo {
    Mudou,
    Confirmou,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventoDoMosaico {
    MudouSelecao,
    Abriu(usize),
    PediuPrevia(usize),
    PediuMenu(Point<Pixels>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventoDoVisor {
    Clicou(PontoDaImagem),
    NaoAbriu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FechouPrevia;

#[derive(IntoElement)]
pub struct Fila { .. }
impl Fila {
    pub fn nova(id: impl Into<ElementId>, eixo: Eixo) -> Self;
    pub fn vao(mut self, vao: f32) -> Self;
    pub fn raio(mut self, raio: f32) -> Self;
    pub fn peca(mut self, chave: impl Into<ElementId>, cor: Color, peca: impl IntoElement) -> Self;
}

#[derive(IntoElement)]
pub struct Fio { .. }
impl Fio {
    pub fn novo(id: impl Into<ElementId>, saida: Point<Pixels>, chegada: Point<Pixels>) -> Self;
    pub fn cor(mut self, cor: Color) -> Self;
    pub fn ao_encostar(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone)]
pub struct Foto { .. }
impl Foto {
    pub fn nova(nome: impl Into<SharedString>, cor: Color, origem: Bounds<Pixels>, altura_por_largura: f32) -> Self;
    pub fn com_imagem(mut self, imagem: Arc<RenderImage>) -> Self;
    pub fn origem(&self) -> Bounds<Pixels>;
    pub fn cor(&self) -> Color;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glifo { .. }
impl Glifo {
    pub const TORRE: Self = Self::novo([0b10101, 0b11111, 0b01110, 0b01110, 0b11111]);
    pub const fn novo(linhas: [u8; LADO]) -> Self;
}

pub enum Icone {
    AbrirFora, Acao, Agenda, Ajuda, Ajustes, Ampliar, Arrastar, Atualizar,
    Audio, Aviso, Baixo, Barra, Biblioteca, BibliotecaCheio, Blocos, Bloquear,
    Buscar, Certo, Cima, Citacao, Codigo, Conectar, Configuracoes, Conversa,
    ConversaCheio, Copiar, Cor, Desfazer, Direita, Duplicado, Editar, Entrada,
    EntradaCheio, Enviar, Esquerda, Estrela, EstrelaCheio, Etiqueta, EtiquetaCheio, Exportar,
    Fechar, FecharPequeno, Filtro, Fixar, FixarCheio, Fonte, Grade, Imagem,
    Importar, Info, Inicio, InicioCheio, Linha, Link, Lista, Lixeira,
    LixeiraCheio, Mais, Menos, Microfone, Modelo, Modelo3d, Mosaico, Navegador,
    Nota, NotaCheio, Ocultar, Opcoes, Ordem, Parar, Pasta, PastaCheio,
    PastaInteligente, Pausar, Pessoa, Recente, RecenteCheio, Recortar, Refazer, Semente,
    Significado, Sino, SinoCheio, Tabela, Tarefa, Titulo, Tocar, Ver,
    Video,
    Proprio(&'static [u8]),
}
impl Icone {
    pub fn cheio(self) -> Self;
}

#[derive(IntoElement)]
pub struct Interruptor { .. }
impl Interruptor {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, chave: Chave) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_trocar(mut self, acao: impl Fn(Chave, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone)]
pub struct ItemDeMenu { .. }
impl ItemDeMenu {
    pub fn novo(rotulo: impl Into<SharedString>) -> Self;
    pub fn icone(mut self, icone: Icone) -> Self;
    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self;
    pub fn natureza(mut self, natureza: Natureza) -> Self;
    pub fn marcado(mut self, estado: Estado) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_escolher(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
    pub fn submenu(mut self, entradas: impl IntoIterator<Item = Entrada>) -> Self;
}

#[derive(IntoElement)]
pub struct ItemDeNavegacao { .. }
impl ItemDeNavegacao {
    pub fn novo(id: impl Into<ElementId>, icone: Icone, nome: impl Into<SharedString>) -> Self;
    pub fn contagem(mut self, contagem: impl Into<SharedString>) -> Self;
    pub fn nivel(mut self, nivel: NivelDaBarra) -> Self;
    pub fn estado(mut self, estado: Estado) -> Self;
    pub fn ao_clicar(mut self, acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self;
    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self;
    pub fn ao_receber(mut self, acao: impl Fn(&ItensArrastados, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItensArrastados(pub Selecao);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Esquerda,
    Direita,
    Cima,
    Baixo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Legenda {
    #[default]
    Oculta,
    Visivel,
}

#[derive(IntoElement)]
pub struct LinhaDeAjuste { .. }
impl LinhaDeAjuste {
    pub fn nova(id: impl Into<ElementId>, rotulo: impl Into<SharedString>, chave: Chave) -> Self;
    pub fn ajuda(mut self, ajuda: impl Into<SharedString>) -> Self;
    pub fn desativada(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_trocar(mut self, acao: impl Fn(Chave, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub indice: usize,
    pub x: f32,
    pub topo: f64,
    pub largura: f32,
    pub altura: f32,
}

#[derive(IntoElement)]
pub struct MarcaDeSelecao { .. }
impl MarcaDeSelecao {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>, marcacao: Marcacao) -> Self;
    pub fn desativada(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_marcar(mut self, acao: impl Fn(Marcacao, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marcacao {
    Vazia,
    Parcial,
    Marcada,
}
impl Marcacao {
    pub fn seguinte(self) -> Self;
}

#[derive(IntoElement)]
pub struct Medidor { .. }
impl Medidor {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, cheias: u8) -> Self;
    pub fn ao_mudar(mut self, acao: impl Fn(u8, &mut Window, &mut App) + 'static) -> Self;
}

pub struct Menu { .. }
impl Focusable for Menu {}
impl Menu {
    pub fn novo(nome: impl Into<SharedString>, entradas: impl IntoIterator<Item = Entrada>, cx: &mut Context<Self>) -> Self;
    pub fn trocar_entradas(&mut self, entradas: impl IntoIterator<Item = Entrada>, cx: &mut Context<Self>);
    pub fn aberto(&self) -> bool;
    pub fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>);
    pub fn abrir_em(&mut self, ponto: Point<Pixels>, janela: &mut Window, cx: &mut Context<Self>);
    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>);
    pub fn alternador(menu: &Entity<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoDeBusca {
    Texto,
    Inteligente,
}

#[derive(IntoElement)]
pub struct Moldura { .. }
impl Moldura {
    pub fn nova(placa: Placa, painel: impl IntoElement) -> Self;
    pub fn na_barra(mut self, item: impl IntoElement) -> Self;
    pub fn ferramenta(mut self, ferramenta: impl IntoElement) -> Self;
    pub fn inspetor(mut self, inspetor: impl IntoElement) -> Self;
    pub fn por_cima(mut self, por_cima: PorCima) -> Self;
    pub fn coluna_lateral(mut self, coluna: Coluna) -> Self;
    pub fn coluna_do_inspetor(mut self, coluna: Coluna) -> Self;
    pub fn ao_recolher(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

impl Mosaico {
    pub fn com_acoes(mut self, acoes: impl Fn(usize, &mut App) -> Vec<BotaoDeIcone> + 'static) -> Self;
}
impl Mosaico {
    pub fn mostrar_colunas(&mut self, colunas: impl IntoIterator<Item = ColunaDaLista>, cx: &mut Context<Self>);
}
pub struct Mosaico { .. }
impl EventEmitter<EventoDoMosaico> for Mosaico {}
impl Focusable for Mosaico {}
impl Mosaico {
    pub fn novo(acervo: Arc<dyn Acervo>, cx: &mut Context<Self>) -> Self;
    pub fn arrastar_arquivos(mut self, caminhos: impl Fn(&Selecao, &mut App) -> Vec<PathBuf> + 'static) -> Self;
    pub fn trocar_coluna(&mut self, minima: f32, cx: &mut Context<Self>);
    pub fn coluna(&self) -> f32;
    pub fn vista(&self) -> Vista;
    pub fn trocar_vista(&mut self, vista: Vista, cx: &mut Context<Self>);
    pub fn mostrar_legendas(&mut self, legenda: Legenda, cx: &mut Context<Self>);
    pub fn esperar(&mut self, frase: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn selecao(&self) -> &Selecao;
    pub fn trocar_selecao(&mut self, selecao: Selecao, cx: &mut Context<Self>);
    pub fn revelar(&mut self, indice: usize, cx: &mut Context<Self>);
    pub fn foto(&self, indice: usize) -> Option<Foto>;
    pub fn contagem(&self) -> Contagem;
    pub fn rolagem(&self) -> f64;
    pub fn rolagem_maxima(&self) -> f64;
    pub fn rolar_ate(&mut self, posicao: f64, cx: &mut Context<Self>);
}
impl Mosaico {
    pub fn trocar_acervo(&mut self, acervo: Arc<dyn Acervo>, janela: &mut Window, cx: &mut Context<Self>);
    pub fn rearrumar(&mut self, acervo: Arc<dyn Acervo>, onde_estava: impl Fn(usize) -> Option<usize> + 'static, cx: &mut Context<Self>);
    pub fn excluir(&mut self, excluidos: &Selecao, acervo: Arc<dyn Acervo>, cx: &mut Context<Self>);
    pub fn farejar(&mut self, acervo: Arc<dyn Acervo>, onde_estava: impl Fn(usize) -> Option<usize>, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Movimento {
    #[default]
    DoSistema,
    Completo,
    Reduzido,
}

#[derive(IntoElement)]
pub struct Murmurio { .. }
impl Murmurio {
    pub fn novo(id: impl Into<ElementId>, carga: Carga, passo: impl Into<SharedString>, imagem: impl IntoElement) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Natureza {
    #[default]
    Comum,
    Apagar,
}

#[derive(IntoElement)]
pub struct Ninhada { .. }
impl Ninhada {
    pub fn nova(id: impl Into<ElementId>, colunas: usize) -> Self;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NivelDaBarra {
    #[default]
    Primeiro,
    Segundo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Onde {
    #[default]
    Painel,
    Chassi,
    Placa,
}

pub struct Palco { .. }
impl Palco {
    pub fn novo(conteudo: impl Into<AnyView>, janela: &Window, cx: &mut Context<Self>) -> Self;
}

#[derive(IntoElement)]
pub struct Paleta { .. }
impl Paleta {
    pub fn nova(id: impl Into<ElementId>, cores: impl IntoIterator<Item = Color>) -> Self;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pedido { .. }
impl Pedido {
    pub fn texto(&self) -> &str;
}

#[derive(IntoElement)]
pub struct Placa { .. }
impl Placa {
    pub fn nova(nome: impl Into<SharedString>) -> Self;
    pub fn no_canto(mut self, botao: impl IntoElement) -> Self;
    pub fn acao(mut self, botao: impl IntoElement) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PontoDaImagem {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PorCima {
    #[default]
    Nada,
    Barra,
    Inspetor,
}

pub struct Preso { .. }
impl Preso {
    pub fn novo(ponto: PontoDaImagem, peca: impl IntoElement) -> Self;
}

pub struct Previa { .. }
impl EventEmitter<FechouPrevia> for Previa {}
impl Focusable for Previa {}
impl Previa {
    pub fn nova(cx: &mut Context<Self>) -> Self;
    pub fn aberta(&self) -> bool;
    pub fn abrir(&mut self, foto: Foto, janela: &mut Window, cx: &mut Context<Self>);
    pub fn trocar_imagem(&mut self, imagem: Arc<RenderImage>, cx: &mut Context<Self>);
    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Procurou {
    pub texto: SharedString,
    pub modo: ModoDeBusca,
}

#[derive(IntoElement)]
pub struct Progresso { .. }
impl Progresso {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, fracao: f32) -> Self;
}

#[derive(IntoElement)]
pub struct Propriedade { .. }
impl Propriedade {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>, valor: impl Into<SharedString>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub largura: f32,
    pub altura: f32,
    pub cor: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quebra {
    Compacta,
    Estreita,
    Media,
    Larga,
}
impl Quebra {
    pub fn da_largura(largura: Pixels) -> Self;
}

#[derive(IntoElement)]
pub struct Ramo { .. }
impl Ramo {
    pub fn novo(id: impl Into<ElementId>, dobra: Dobra) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resposta {
    Confirmou,
    Cancelou,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolagem {
    pub posicao: f64,
    pub visivel: f64,
    pub total: f64,
}

#[derive(IntoElement)]
pub struct Segmentado { .. }
impl Segmentado {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, escolhida: usize) -> Self;
    pub fn opcao(mut self, nome: impl Into<SharedString>) -> Self;
    pub fn opcao_com_icone(mut self, icone: Icone, nome: impl Into<SharedString>) -> Self;
    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self;
    pub fn ao_escolher(mut self, acao: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selecao { .. }
impl Selecao {
    pub fn nenhuma() -> Self;
    pub fn so(indice: usize) -> Self;
    pub fn da_faixa(faixa: Range<usize>) -> Self;
    pub fn vazia(&self) -> bool;
    pub fn quantos(&self) -> usize;
    pub fn contem(&self, indice: usize) -> bool;
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_;
    pub fn faixas(&self) -> &[Range<usize>];
    pub fn juntar(&mut self, nova: Range<usize>);
    pub fn tirar(&mut self, indice: usize);
}

pub struct Seletor { .. }
impl EventEmitter<Escolheu> for Seletor {}
impl Focusable for Seletor {}
impl Seletor {
    pub fn novo(nome: impl Into<SharedString>, opcoes: impl IntoIterator<Item = impl Into<SharedString>>, cx: &mut Context<Self>) -> Self;
    pub fn exemplo(mut self, exemplo: impl Into<SharedString>) -> Self;
    pub fn escolhida(&self) -> Option<usize>;
    pub fn escolher(&mut self, indice: Option<usize>, cx: &mut Context<Self>);
    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>);
    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>);
    pub fn ativar(&mut self, cx: &mut Context<Self>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Som {
    Tocando,
    Parado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sugestao<C> { .. }
impl<C> Sugestao<C> {
    pub fn nova(chave: C, nome: impl Into<SharedString>) -> Self;
    pub fn numero(mut self, numero: u64) -> Self;
}

#[derive(IntoElement, Default)]
pub struct SuperficieFlutuante { .. }
impl SuperficieFlutuante {
    pub fn nova() -> Self;
    pub fn desdobrar(mut self, id: impl Into<ElementId>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tamanho {
    Medio,
    Grande,
}

#[derive(IntoElement)]
pub struct Tecer { .. }
impl Tecer {
    pub fn novo(id: impl Into<ElementId>, conteudo: impl IntoElement) -> Self;
    pub fn raio(mut self, raio: f32) -> Self;
    pub fn fundo(mut self, fundo: Color) -> Self;
}

#[derive(IntoElement)]
pub struct Texto { .. }
impl Texto {
    pub fn novo(conteudo: impl Into<SharedString>, estilo: TypeStyle) -> Self;
    pub fn id(mut self, id: impl Into<ElementId>) -> Self;
    pub fn mudo(mut self) -> Self;
    pub fn cor(mut self, cor: Color) -> Self;
    pub fn cortado(mut self) -> Self;
    pub fn cortado_no_meio(mut self) -> Self;
}

#[derive(IntoElement)]
pub struct TituloDeGrupo { .. }
impl TituloDeGrupo {
    pub fn novo(nome: impl Into<SharedString>) -> Self;
    pub fn onde(mut self, onde: Onde) -> Self;
}

#[derive(IntoElement)]
pub struct Trilha { .. }
impl Trilha {
    pub fn nova(id: impl Into<ElementId>, atual: impl Into<SharedString>) -> Self;
    pub fn anterior(mut self, nome: impl Into<SharedString>, ir: impl Fn(&mut Window, &mut App) + 'static) -> Self;
}

#[derive(IntoElement)]
pub struct Trinado { .. }
impl Trinado {
    pub fn novo(id: impl Into<ElementId>, frase: impl Into<SharedString>, cores: [Color; PECAS]) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrocouNumero(pub i64);

#[derive(IntoElement)]
pub struct Vazio { .. }
impl Vazio {
    pub fn novo(icone: Icone, titulo: impl Into<SharedString>, frase: impl Into<SharedString>) -> Self;
    pub fn acao(mut self, acao: impl IntoElement) -> Self;
}

pub struct Visor { .. }
impl EventEmitter<EventoDoVisor> for Visor {}
impl Focusable for Visor {}
impl Visor {
    pub fn novo(cx: &mut Context<Self>) -> Self;
    pub fn com_fundo(mut self, tom: fn(&Theme) -> Color) -> Self;
    pub fn prender(mut self, presos: impl Fn(&mut App) -> Vec<Preso> + 'static) -> Self;
    pub fn mostrar(&mut self, foto: Foto, abrir: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static, cx: &mut Context<Self>);
    pub fn tirar(&mut self, cx: &mut Context<Self>);
    pub fn zoom(&self) -> Option<f32>;
    pub fn trocar_zoom(&mut self, zoom: f32, cx: &mut Context<Self>);
    pub fn mostrar_inteira(&mut self, cx: &mut Context<Self>);
    pub fn na_tela(&self, ponto: PontoDaImagem) -> Option<Point<Pixels>>;
    pub fn na_imagem(&self, ponto: Point<Pixels>) -> Option<PontoDaImagem>;
    pub fn deslizante(visor: &Entity<Self>, cx: &App) -> Deslizante;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vista {
    #[default]
    Mosaico,
    Grade,
    Lista,
}

pub mod acoes {
    pub struct Colar;
    pub struct Copiar;
    pub struct Desfazer;
    pub struct EscolherTudo;
    pub struct Recortar;
    pub struct Refazer;
    pub struct Avancar;
    pub struct Confirmar;
    pub struct Fechar;
    pub struct Voltar;
    pub struct Procurar;
}

pub fn acompanhar_sistema(janela: &Window, cx: &mut App);

pub fn iniciar(cx: &mut App, marca: Brand, modo: ColorMode) -> Result<()>;

pub fn migrar(partida: Bounds<Pixels>, pasta: impl Into<ElementId>, cores: [Color; 3], janela: &mut Window, cx: &mut App);

pub fn tinta(cor: Color) -> Hsla;

pub fn trocar_aspecto(cx: &mut App, aspecto: Aspecto);

pub fn trocar_glifo(cx: &mut App, glifo: Glifo);

pub fn trocar_marca(cx: &mut App, marca: Brand, glifo: Glifo);

pub fn trocar_modo(cx: &mut App, modo: ColorMode);

pub fn trocar_movimento(cx: &mut App, movimento: Movimento);
```
