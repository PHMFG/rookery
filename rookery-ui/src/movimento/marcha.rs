use std::time::{Duration, Instant};

use rookery_tokens::{Curva, tempo};

use crate::movimento::curva::andado;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sentido {
    Ida,
    Volta,
}

impl Sentido {
    fn outro(self) -> Self {
        match self {
            Self::Ida => Self::Volta,
            Self::Volta => Self::Ida,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Marcha {
    total: u32,
    partida: u32,
    sentido: Sentido,
    desde: Instant,
}

pub(crate) fn batidas(duracao: Duration) -> u32 {
    (duracao.as_secs_f64() / tempo::BATIDA.as_secs_f64()).round() as u32
}

impl Marcha {
    pub fn nova(duracao: Duration, desde: Instant) -> Self {
        Self::de_batidas(batidas(duracao), desde)
    }

    pub fn de_batidas(total: u32, desde: Instant) -> Self {
        Self {
            total,
            partida: 0,
            sentido: Sentido::Ida,
            desde,
        }
    }

    pub fn no_fim(duracao: Duration, desde: Instant) -> Self {
        let marcha = Self::nova(duracao, desde);
        Self {
            partida: marcha.total,
            ..marcha
        }
    }

    pub fn voltando(duracao: Duration, desde: Instant) -> Self {
        let total = batidas(duracao);
        Self {
            partida: total,
            sentido: Sentido::Volta,
            ..Self::de_batidas(total, desde)
        }
    }

    pub fn batida(&self, agora: Instant) -> u32 {
        let andadas = match agora.checked_duration_since(self.desde) {
            Some(passou) => (passou.as_nanos() / tempo::BATIDA.as_nanos()) as u32 + 1,
            None => 0,
        };
        match self.sentido {
            Sentido::Ida => self.partida.saturating_add(andadas).min(self.total),
            Sentido::Volta => self.partida.saturating_sub(andadas),
        }
    }

    pub fn tempo(&self, agora: Instant) -> f32 {
        self.batida(agora) as f32 / self.total.max(1) as f32
    }

    pub fn andado(&self, curva: Curva, agora: Instant) -> f32 {
        andado(curva, self.tempo(agora))
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        self.batida(agora)
            == match self.sentido {
                Sentido::Ida => self.total,
                Sentido::Volta => 0,
            }
    }

    pub fn fim(&self) -> Instant {
        self.desde + tempo::BATIDA * self.total.saturating_sub(self.partida)
    }

    pub fn inverter(&mut self, agora: Instant) {
        self.partida = self.batida(agora);
        self.sentido = self.sentido.outro();
        self.desde = agora;
    }

    pub fn proxima(&self, agora: Instant) -> Option<Instant> {
        if self.acabou(agora) {
            return None;
        }
        let Some(passou) = agora.checked_duration_since(self.desde) else {
            return Some(self.desde);
        };
        let dadas = (passou.as_nanos() / tempo::BATIDA.as_nanos()) as u32 + 1;
        Some(self.desde + tempo::BATIDA * dadas)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Deslize {
    desde: Instant,
    duracao: Duration,
}

pub(crate) fn fracao(passou: Duration, duracao: Duration) -> f32 {
    (passou.as_secs_f32() / duracao.as_secs_f32()).min(1.0)
}

impl Deslize {
    pub fn novo(duracao: Duration, desde: Instant) -> Self {
        Self { desde, duracao }
    }

    pub fn tempo(&self, agora: Instant) -> f32 {
        fracao(agora.saturating_duration_since(self.desde), self.duracao)
    }

    pub fn andado(&self, curva: Curva, agora: Instant) -> f32 {
        andado(curva, self.tempo(agora))
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        agora.saturating_duration_since(self.desde) >= self.duracao
    }
}

pub(crate) fn volta(decorrido: Duration, duracao: Duration) -> u32 {
    let dadas = decorrido.as_nanos() / tempo::BATIDA.as_nanos();
    (dadas % u128::from(batidas(duracao).max(1))) as u32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Repeticao {
    guardado: Duration,
    desde: Option<Instant>,
}

impl Repeticao {
    pub fn seguir(&mut self, agora: Instant) {
        self.desde.get_or_insert(agora);
    }

    pub fn parar(&mut self, agora: Instant) {
        self.guardado = self.decorrido(agora);
        self.desde = None;
    }

    pub fn decorrido(&self, agora: Instant) -> Duration {
        let andando = self.desde.map_or(Duration::ZERO, |desde| {
            agora.saturating_duration_since(desde)
        });
        self.guardado + andando
    }

    pub fn proxima(&self, agora: Instant) -> Option<Instant> {
        self.desde?;
        let dentro = self.decorrido(agora).as_nanos() % tempo::BATIDA.as_nanos();
        let falta = tempo::BATIDA.as_nanos() - dentro;
        Some(agora + Duration::from_nanos(u64::try_from(falta).unwrap_or(u64::MAX)))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn depois(inicio: Instant, batidas: u32) -> Instant {
        inicio + tempo::BATIDA * batidas
    }

    #[test]
    fn cada_tempo_do_livro_tem_as_batidas_do_livro() {
        let contadas = [
            tempo::TEXTO,
            tempo::RESPOSTA,
            tempo::TROCA,
            tempo::DESLIZE,
            tempo::CONTEUDO,
            tempo::TRAVESSIA,
            tempo::MARCA,
            tempo::ESPERA,
        ]
        .map(batidas);
        assert_eq!(contadas, [6, 10, 14, 12, 25, 36, 64, 84]);
    }

    #[test]
    fn a_primeira_batida_vale_no_primeiro_quadro() {
        let inicio = Instant::now();
        let marcha = Marcha::nova(tempo::RESPOSTA, inicio);
        assert_eq!(marcha.batida(inicio), 1);
        assert_eq!(marcha.batida(depois(inicio, 1)), 2);
        assert_eq!(marcha.batida(depois(inicio, 40)), 10);
        assert_eq!(marcha.proxima(inicio), Some(depois(inicio, 1)));
        assert_eq!(marcha.proxima(depois(inicio, 9)), None);
    }

    #[test]
    fn marcha_marcada_para_depois_espera_a_vez() {
        let inicio = Instant::now();
        let marcha = Marcha::nova(tempo::RESPOSTA, depois(inicio, 3));
        assert_eq!(marcha.batida(inicio), 0);
        assert_eq!(marcha.proxima(inicio), Some(depois(inicio, 3)));
        assert!(!marcha.acabou(inicio));
    }

    #[test]
    fn inverter_no_meio_volta_da_batida_em_que_estava() {
        let inicio = Instant::now();
        let mut marcha = Marcha::nova(tempo::TROCA, inicio);
        let meio = depois(inicio, 5);
        assert_eq!(marcha.batida(meio), 6);
        marcha.inverter(meio);
        assert_eq!(marcha.sentido, Sentido::Volta);
        assert_eq!(marcha.batida(meio), 5);
        assert!(marcha.acabou(depois(meio, 5)));
        marcha.inverter(depois(meio, 1));
        assert_eq!(marcha.batida(depois(meio, 1)), 5);
        assert!(marcha.acabou(depois(meio, 12)));
        assert_eq!(marcha.tempo(depois(meio, 12)), 1.0);
    }

    #[test]
    fn voltando_comeca_cheia_e_esvazia_na_duracao() {
        let inicio = Instant::now();
        let marcha = Marcha::voltando(tempo::TEXTO, inicio);
        assert_eq!(marcha.batida(inicio), 5);
        assert_eq!(marcha.batida(depois(inicio, 2)), 3);
        assert!(!marcha.acabou(depois(inicio, 4)));
        assert!(marcha.acabou(depois(inicio, 5)));
        assert_eq!(marcha.tempo(depois(inicio, 5)), 0.0);
    }

    #[test]
    fn voltando_espera_o_seu_inicio_cheia() {
        let inicio = Instant::now();
        let marcha = Marcha::voltando(tempo::TEXTO, depois(inicio, 3));
        assert_eq!(marcha.batida(inicio), 6);
        assert_eq!(marcha.proxima(inicio), Some(depois(inicio, 3)));
    }

    #[test]
    fn deslize_anda_sem_batida() {
        let inicio = Instant::now();
        let deslize = Deslize::novo(Duration::from_millis(400), inicio);
        let quarto = inicio + Duration::from_millis(100);
        assert!((deslize.tempo(quarto) - 0.25).abs() < 0.001);
        assert!(!deslize.acabou(quarto));
        assert!(deslize.acabou(inicio + Duration::from_millis(400)));
    }

    #[test]
    fn espera_para_e_continua_de_onde_estava() {
        let inicio = Instant::now();
        let mut espera = Repeticao::default();
        let batida = |espera: &Repeticao, agora| volta(espera.decorrido(agora), tempo::ESPERA);
        espera.seguir(inicio);
        let parou = depois(inicio, 10);
        assert_eq!(batida(&espera, parou), 10);
        espera.parar(parou);
        assert_eq!(espera.proxima(parou), None);
        assert_eq!(batida(&espera, depois(parou, 50)), 10);
        espera.seguir(depois(parou, 50));
        assert_eq!(batida(&espera, depois(parou, 52)), 12);
        assert_eq!(batida(&espera, depois(parou, 124)), 0);
        assert_eq!(espera.proxima(depois(parou, 52)), Some(depois(parou, 53)));
    }
}
