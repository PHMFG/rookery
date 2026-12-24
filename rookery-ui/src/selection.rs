use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selecao {
    faixas: Vec<Range<usize>>,
}

impl Selecao {
    pub fn nenhuma() -> Self {
        Self::default()
    }

    pub fn so(indice: usize) -> Self {
        Self::da_faixa(indice..indice + 1)
    }

    pub fn da_faixa(faixa: Range<usize>) -> Self {
        Self {
            faixas: if faixa.is_empty() {
                Vec::new()
            } else {
                vec![faixa]
            },
        }
    }

    pub fn vazia(&self) -> bool {
        self.faixas.is_empty()
    }

    pub fn quantos(&self) -> usize {
        self.faixas.iter().map(ExactSizeIterator::len).sum()
    }

    pub fn contem(&self, indice: usize) -> bool {
        let seguinte = self.faixas.partition_point(|faixa| faixa.end <= indice);
        self.faixas
            .get(seguinte)
            .is_some_and(|faixa| faixa.contains(&indice))
    }

    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.faixas.iter().cloned().flatten()
    }

    pub fn faixas(&self) -> &[Range<usize>] {
        &self.faixas
    }

    pub(crate) fn sem_os_escolhidos(&self, antigo: usize) -> Option<usize> {
        let mut antes = 0;
        for faixa in &self.faixas {
            if faixa.contains(&antigo) {
                return None;
            }
            if faixa.start > antigo {
                break;
            }
            antes += faixa.len();
        }
        Some(antigo - antes)
    }

    pub(crate) fn onde_estava(&self, novo: usize) -> usize {
        self.faixas.iter().fold(novo, |posicao, faixa| {
            if faixa.start <= posicao {
                posicao + faixa.len()
            } else {
                posicao
            }
        })
    }

    pub fn juntar(&mut self, nova: Range<usize>) {
        if nova.is_empty() {
            return;
        }
        let primeira = self.faixas.partition_point(|faixa| faixa.end < nova.start);
        let depois = self.faixas.partition_point(|faixa| faixa.start <= nova.end);
        let tocadas = &self.faixas[primeira..depois];
        let inicio = tocadas
            .first()
            .map_or(nova.start, |faixa| faixa.start.min(nova.start));
        let fim = tocadas
            .last()
            .map_or(nova.end, |faixa| faixa.end.max(nova.end));
        self.faixas
            .splice(primeira..depois, std::iter::once(inicio..fim));
    }

    pub fn tirar(&mut self, indice: usize) {
        let achada = self.faixas.partition_point(|faixa| faixa.end <= indice);
        let Some(faixa) = self.faixas.get(achada).cloned() else {
            return;
        };
        if faixa.contains(&indice) {
            let restos = [faixa.start..indice, indice + 1..faixa.end];
            self.faixas.splice(
                achada..=achada,
                restos.into_iter().filter(|resto| !resto.is_empty()),
            );
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Escolha {
    selecao: Selecao,
    antes_da_ancora: Selecao,
    ancora: Option<usize>,
    em_foco: Option<usize>,
}

impl Escolha {
    pub fn selecao(&self) -> &Selecao {
        &self.selecao
    }

    pub fn em_foco(&self) -> Option<usize> {
        self.em_foco
    }

    pub fn trocar(&mut self, selecao: Selecao) {
        self.antes_da_ancora = Selecao::nenhuma();
        self.ancora = None;
        self.em_foco = self
            .em_foco
            .filter(|indice| selecao.contem(*indice))
            .or_else(|| selecao.indices().next());
        self.selecao = selecao;
    }

    pub fn so(&mut self, indice: usize) {
        self.antes_da_ancora = Selecao::nenhuma();
        self.fincar(indice);
        self.selecao = Selecao::so(indice);
    }

    pub fn somar(&mut self, indice: usize) {
        self.antes_da_ancora = self.selecao.clone();
        self.fincar(indice);
        self.selecao.juntar(indice..indice + 1);
    }

    pub fn tirar(&mut self, indice: usize) {
        self.selecao.tirar(indice);
        self.antes_da_ancora = self.selecao.clone();
        self.fincar(indice);
    }

    pub fn estender_ate(&mut self, indice: usize) {
        let ancora = *self.ancora.get_or_insert(self.em_foco.unwrap_or(indice));
        let faixa = ancora.min(indice)..ancora.max(indice) + 1;
        self.selecao = self.antes_da_ancora.clone();
        self.selecao.juntar(faixa);
        self.em_foco = Some(indice);
    }

    fn fincar(&mut self, indice: usize) {
        self.ancora = Some(indice);
        self.em_foco = Some(indice);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com(faixas: &[Range<usize>]) -> Selecao {
        let mut selecao = Selecao::nenhuma();
        for faixa in faixas {
            selecao.juntar(faixa.clone());
        }
        selecao
    }

    #[test]
    fn faixas_que_se_tocam_viram_uma() {
        assert_eq!(com(&[5..6, 0..2, 2..5, 9..10]).faixas(), [0..6, 9..10]);
        assert_eq!(com(&[0..10, 3..4]).faixas(), [Range { start: 0, end: 10 }]);
        assert_eq!(com(&[4..5, 8..9, 0..20]).quantos(), 20);
    }

    #[test]
    fn tirar_do_meio_parte_a_faixa() {
        let mut selecao = com(&[Range { start: 0, end: 5 }]);
        selecao.tirar(2);
        assert_eq!(selecao.faixas(), [0..2, 3..5]);
        selecao.tirar(9);
        selecao.tirar(0);
        assert_eq!(selecao.indices().collect::<Vec<_>>(), [1, 3, 4]);
        assert!(!selecao.contem(0) && selecao.contem(3) && !selecao.contem(5));
    }

    #[test]
    fn shift_troca_a_faixa_e_guarda_o_que_veio_antes() {
        let mut escolha = Escolha::default();
        escolha.so(2);
        escolha.somar(10);
        escolha.estender_ate(13);
        assert_eq!(escolha.selecao().faixas(), [2..3, 10..14]);
        escolha.estender_ate(8);
        assert_eq!(escolha.selecao().faixas(), [2..3, 8..11]);
        assert_eq!(escolha.em_foco(), Some(8));
    }

    #[test]
    fn cem_mil_itens_escolhidos_ocupam_uma_faixa() {
        let tudo = Selecao::da_faixa(0..100_000);
        assert_eq!((tudo.quantos(), tudo.faixas().len()), (100_000, 1));
        assert!(tudo.contem(99_999));
    }
}
