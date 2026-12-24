use std::ops::Range;
use std::time::{Duration, Instant};

pub(super) const REPOUSO: Duration = Duration::from_millis(250);
const TELAS_A_FRENTE: f64 = 0.5;
const TELAS_ATRAS: f64 = 0.15;
const TELAS_EM_REPOUSO: f64 = 0.35;

#[derive(Clone, Copy)]
enum Sentido {
    Subindo,
    Descendo,
}

#[derive(Default)]
pub(super) struct Preparo {
    rolou: Option<(Sentido, Instant)>,
}

impl Preparo {
    pub fn rolou(&mut self, de: f64, para: f64, agora: Instant) {
        let sentido = if para < de {
            Sentido::Subindo
        } else {
            Sentido::Descendo
        };
        self.rolou = Some((sentido, agora));
    }

    pub fn faixa(&self, visivel: Range<f64>, agora: Instant) -> Range<f64> {
        let tela = visivel.end - visivel.start;
        let (acima, abaixo) = match self.sentido(agora) {
            Some(Sentido::Subindo) => (TELAS_A_FRENTE, TELAS_ATRAS),
            Some(Sentido::Descendo) => (TELAS_ATRAS, TELAS_A_FRENTE),
            None => (TELAS_EM_REPOUSO, TELAS_EM_REPOUSO),
        };
        visivel.start - tela * acima..visivel.end + tela * abaixo
    }

    pub fn rolando(&self, agora: Instant) -> bool {
        self.sentido(agora).is_some()
    }

    fn sentido(&self, agora: Instant) -> Option<Sentido> {
        self.rolou
            .filter(|(_, quando)| agora.saturating_duration_since(*quando) < REPOUSO)
            .map(|(sentido, _)| sentido)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn prepara_mais_para_o_lado_em_que_a_pessoa_rola() {
        let agora = Instant::now();
        let mut preparo = Preparo::default();
        assert_eq!(preparo.faixa(1000.0..2000.0, agora), 650.0..2350.0);
        preparo.rolou(1000.0, 1010.0, agora);
        assert_eq!(preparo.faixa(1000.0..2000.0, agora), 850.0..2500.0);
        preparo.rolou(1010.0, 1000.0, agora);
        assert_eq!(preparo.faixa(1000.0..2000.0, agora), 500.0..2150.0);
    }

    #[test]
    fn volta_a_preparar_os_dois_lados_quando_a_rolagem_para() {
        let agora = Instant::now();
        let mut preparo = Preparo::default();
        preparo.rolou(0.0, 10.0, agora);
        assert_eq!(
            preparo.faixa(1000.0..2000.0, agora + REPOUSO),
            650.0..2350.0
        );
    }

    #[test]
    fn um_passo_da_seta_cabe_no_que_ja_esta_pronto() {
        let janela = 0.0..800.0;
        let passo = 276.0;
        let pronto = Preparo::default().faixa(janela.clone(), Instant::now());
        assert!(pronto.start <= janela.start - passo && pronto.end >= janela.end + passo);
    }
}
