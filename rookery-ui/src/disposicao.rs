use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub indice: usize,
    pub x: f32,
    pub topo: f64,
    pub largura: f32,
    pub altura: f32,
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
}

impl Disposicao {
    pub fn calcular(
        alturas_por_largura: impl ExactSizeIterator<Item = f32>,
        largura: f32,
        coluna_minima: f32,
        vao: f32,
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
            coluna.fim += altura + f64::from(vao);
        }
        Self {
            colunas,
            largura_da_coluna,
            vao,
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
        let x = numero as f32 * (self.largura_da_coluna + self.vao);
        (primeiro..coluna.indices.len())
            .take_while(move |posicao| coluna.topos[*posicao] < faixa.end)
            .map(move |posicao| {
                let topo = coluna.topos[posicao];
                let seguinte = coluna.topos.get(posicao + 1).copied().unwrap_or(coluna.fim);
                Lugar {
                    indice: coluna.indices[posicao] as usize,
                    x,
                    topo,
                    largura: self.largura_da_coluna,
                    altura: (seguinte - topo) as f32 - self.vao,
                }
            })
            .filter(move |lugar| lugar.topo + f64::from(lugar.altura) > faixa.start)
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
    fn acervo_vazio_nao_tem_altura() {
        assert_eq!(quadrados(0, 100.0).altura(), 0.0);
    }
}
