use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub indice: usize,
    pub x: f32,
    pub topo: f64,
    pub largura: f32,
    pub altura: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direcao {
    Acima,
    Abaixo,
    Esquerda,
    Direita,
}

#[derive(Debug, Default)]
struct Coluna {
    indices: Vec<u32>,
    topos: Vec<f64>,
    fim: f64,
}

#[derive(Debug)]
pub struct Disposicao {
    colunas: Vec<Coluna>,
    largura_da_coluna: f32,
    vao: f32,
    legenda: f32,
}

impl Disposicao {
    pub fn calcular(
        alturas_por_largura: impl ExactSizeIterator<Item = f32>,
        largura: f32,
        coluna_minima: f32,
        vao: f32,
    ) -> Self {
        Self::com_legenda(alturas_por_largura, largura, coluna_minima, vao, 0.0)
    }

    pub(crate) fn em_lista(total: usize, largura: f32, altura: f32) -> Self {
        let largura = largura.max(1.0);
        Self::calcular((0..total).map(|_| altura / largura), largura, largura, 0.0)
    }

    pub(crate) fn com_legenda(
        alturas_por_largura: impl ExactSizeIterator<Item = f32>,
        largura: f32,
        coluna_minima: f32,
        vao: f32,
        legenda: f32,
    ) -> Self {
        let quantas = ((largura + vao) / (coluna_minima + vao)).floor().max(1.0);
        let largura_da_coluna = ((largura + vao) / quantas - vao).max(1.0);
        let por_coluna = alturas_por_largura.len() / quantas as usize + 1;
        let mut colunas: Vec<Coluna> = (0..quantas as usize)
            .map(|_| Coluna {
                indices: Vec::with_capacity(por_coluna),
                topos: Vec::with_capacity(por_coluna),
                fim: 0.0,
            })
            .collect();
        for (indice, proporcao) in alturas_por_largura.enumerate() {
            let altura = f64::from((largura_da_coluna * proporcao).round().max(1.0));
            let coluna = mais_curta(&mut colunas);
            coluna.indices.push(indice as u32);
            coluna.topos.push(coluna.fim);
            coluna.fim += altura + f64::from(vao + legenda);
        }
        Self {
            colunas,
            largura_da_coluna,
            vao,
            legenda,
        }
    }

    pub fn altura(&self) -> f64 {
        let fim = self
            .colunas
            .iter()
            .fold(0.0, |maior: f64, c| maior.max(c.fim));
        (fim - f64::from(self.vao)).max(0.0)
    }

    pub fn na_faixa(&self, faixa: Range<f64>) -> impl Iterator<Item = Lugar> + '_ {
        self.colunas
            .iter()
            .enumerate()
            .flat_map(move |(numero, coluna)| self.lugares(numero, coluna, faixa.clone()))
    }

    pub(crate) fn lugar_do(&self, indice: usize) -> Option<Lugar> {
        self.achar(indice)
            .map(|(numero, posicao)| self.lugar(numero, posicao))
    }

    pub(crate) fn no_ponto(&self, x: f32, y: f64) -> Option<Lugar> {
        let passo = self.largura_da_coluna + self.vao;
        let numero = (x / passo).floor();
        if numero < 0.0 || numero as usize >= self.colunas.len() {
            return None;
        }
        let numero = numero as usize;
        let lugar = self.lugar(numero, self.mais_perto(numero, y)?);
        let fim = lugar.topo + f64::from(lugar.altura + self.legenda);
        (x < lugar.x + lugar.largura && (lugar.topo..fim).contains(&y)).then_some(lugar)
    }

    pub(crate) fn vizinho(&self, indice: usize, direcao: Direcao) -> Option<usize> {
        let (numero, posicao) = self.achar(indice)?;
        let ao_lado = |numero: Option<usize>| {
            let numero = numero.filter(|numero| *numero < self.colunas.len())?;
            let lugar = self.lugar_do(indice)?;
            let meio = lugar.topo + f64::from(lugar.altura) / 2.0;
            Some((numero, self.mais_perto(numero, meio)?))
        };
        let (numero, posicao) = match direcao {
            Direcao::Acima => (numero, posicao.checked_sub(1)?),
            Direcao::Abaixo => (numero, posicao + 1),
            Direcao::Esquerda => ao_lado(numero.checked_sub(1))?,
            Direcao::Direita => ao_lado(Some(numero + 1))?,
        };
        let achado = self.colunas[numero].indices.get(posicao)?;
        Some(*achado as usize)
    }

    fn achar(&self, indice: usize) -> Option<(usize, usize)> {
        let procurado = u32::try_from(indice).ok()?;
        self.colunas
            .iter()
            .enumerate()
            .find_map(|(numero, coluna)| {
                let posicao = coluna.indices.binary_search(&procurado).ok()?;
                Some((numero, posicao))
            })
    }

    fn mais_perto(&self, numero: usize, y: f64) -> Option<usize> {
        let topos = &self.colunas[numero].topos;
        let seguinte = topos.partition_point(|topo| *topo <= y);
        (!topos.is_empty()).then(|| seguinte.saturating_sub(1))
    }

    fn lugar(&self, numero: usize, posicao: usize) -> Lugar {
        let coluna = &self.colunas[numero];
        let topo = coluna.topos[posicao];
        let seguinte = coluna.topos.get(posicao + 1).copied().unwrap_or(coluna.fim);
        Lugar {
            indice: coluna.indices[posicao] as usize,
            x: numero as f32 * (self.largura_da_coluna + self.vao),
            topo,
            largura: self.largura_da_coluna,
            altura: (seguinte - topo) as f32 - self.vao - self.legenda,
        }
    }

    fn lugares<'a>(
        &'a self,
        numero: usize,
        coluna: &'a Coluna,
        faixa: Range<f64>,
    ) -> impl Iterator<Item = Lugar> + 'a {
        let primeiro = coluna
            .topos
            .partition_point(|topo| *topo <= faixa.start)
            .saturating_sub(1);
        (primeiro..coluna.indices.len())
            .take_while(move |posicao| coluna.topos[*posicao] < faixa.end)
            .map(move |posicao| self.lugar(numero, posicao))
            .filter(move |lugar| lugar.topo + f64::from(lugar.altura + self.legenda) > faixa.start)
    }
}

fn mais_curta(colunas: &mut [Coluna]) -> &mut Coluna {
    colunas
        .iter_mut()
        .min_by(|a, b| a.fim.total_cmp(&b.fim))
        .expect("sempre há pelo menos uma coluna")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn quadrados(quantos: usize, largura: f32) -> Disposicao {
        Disposicao::calcular((0..quantos).map(|_| 1.0), largura, 100.0, 10.0)
    }

    #[test]
    fn colunas_ocupam_a_largura_toda() {
        let disposicao = quadrados(6, 350.0);
        let lugares: Vec<_> = disposicao.na_faixa(0.0..1.0).collect();
        assert_eq!(lugares.len(), 3);
        assert_eq!(lugares[2].x + lugares[2].largura, 350.0);
    }

    #[test]
    fn janela_mais_estreita_que_a_coluna_mostra_uma_so() {
        let disposicao = quadrados(2, 40.0);
        let lugares: Vec<_> = disposicao.na_faixa(0.0..1000.0).collect();
        assert_eq!(lugares.len(), 2);
        assert!(
            lugares
                .iter()
                .all(|lugar| lugar.x == 0.0 && lugar.largura == 40.0)
        );
    }

    #[test]
    fn item_vai_para_a_coluna_mais_curta() {
        let proporcoes = [3.0, 1.0, 1.0];
        let disposicao = Disposicao::calcular(proporcoes.into_iter(), 210.0, 100.0, 10.0);
        let terceiro = disposicao
            .na_faixa(0.0..1000.0)
            .find(|lugar| lugar.indice == 2)
            .unwrap();
        assert_eq!((terceiro.x, terceiro.topo), (110.0, 110.0));
    }

    #[test]
    fn faixa_traz_so_o_que_aparece_nela() {
        let disposicao = quadrados(100, 100.0);
        let indices: Vec<_> = disposicao
            .na_faixa(105.0..225.0)
            .map(|lugar| lugar.indice)
            .collect();
        assert_eq!(indices, [1, 2]);
    }

    #[test]
    fn ultima_posicao_de_cem_mil_itens_nao_perde_precisao() {
        let disposicao = quadrados(100_000, 100.0);
        assert_eq!(disposicao.altura(), 100_000.0 * 110.0 - 10.0);
        let ultimo = disposicao
            .na_faixa(disposicao.altura() - 1.0..disposicao.altura())
            .last()
            .unwrap();
        assert_eq!((ultimo.indice, ultimo.altura), (99_999, 100.0));
    }

    #[test]
    fn setas_seguem_o_desenho_e_nao_a_ordem() {
        let proporcoes = [3.0, 1.0, 1.0, 1.0];
        let disposicao = Disposicao::calcular(proporcoes.into_iter(), 210.0, 100.0, 10.0);
        let vizinho = |indice, direcao| disposicao.vizinho(indice, direcao);
        assert_eq!(vizinho(1, Direcao::Abaixo), Some(2));
        assert_eq!(vizinho(1, Direcao::Acima), None);
        assert_eq!(vizinho(0, Direcao::Direita), Some(2));
        assert_eq!(vizinho(2, Direcao::Esquerda), Some(0));
        assert_eq!(vizinho(2, Direcao::Direita), None);
        assert_eq!(vizinho(0, Direcao::Abaixo), None);
    }

    #[test]
    fn ponto_no_vao_nao_acerta_ninguem() {
        let disposicao = quadrados(4, 210.0);
        let no_ponto = |x, y| disposicao.no_ponto(x, y).map(|lugar| lugar.indice);
        assert_eq!(no_ponto(50.0, 50.0), Some(0));
        assert_eq!(no_ponto(105.0, 50.0), None);
        assert_eq!(no_ponto(50.0, 105.0), None);
        assert_eq!(no_ponto(150.0, 150.0), Some(3));
        assert_eq!(no_ponto(-1.0, 50.0), None);
        assert_eq!(no_ponto(150.0, 900.0), None);
    }

    #[test]
    fn a_legenda_abre_espaco_embaixo_e_tambem_e_do_item() {
        let quadrados = (0..4).map(|_| 1.0);
        let disposicao = Disposicao::com_legenda(quadrados, 210.0, 100.0, 10.0, 20.0);
        let terceiro = disposicao.lugar_do(2).unwrap();
        assert_eq!((terceiro.topo, terceiro.altura), (130.0, 100.0));
        assert_eq!(disposicao.altura(), 250.0);
        let na_legenda = disposicao.no_ponto(50.0, 110.0).map(|lugar| lugar.indice);
        assert_eq!(na_legenda, Some(0));
        assert!(disposicao.no_ponto(50.0, 125.0).is_none());
    }

    #[test]
    fn a_lista_tem_uma_linha_por_item() {
        let lista = Disposicao::em_lista(100_000, 713.0, 36.0);
        let decimo = lista.lugar_do(10).unwrap();
        assert_eq!(
            (decimo.topo, decimo.altura, decimo.largura),
            (360.0, 36.0, 713.0)
        );
        assert_eq!(lista.altura(), 3_600_000.0);
    }

    #[test]
    fn acervo_vazio_nao_tem_altura() {
        assert_eq!(quadrados(0, 100.0).altura(), 0.0);
    }
}
