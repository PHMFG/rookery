use rookery_tokens::Curve;

const MAIOR_PASSAGEM: f32 = 12.0;
const PASSOS_DE_BUSCA: usize = 24;

pub(crate) fn andado(curva: Curve, tempo: f32) -> f32 {
    if tempo <= 0.0 {
        return 0.0;
    }
    if tempo >= 1.0 {
        return 1.0;
    }
    let (mut menor, mut maior) = (0.0, 1.0);
    for _ in 0..PASSOS_DE_BUSCA {
        let meio = (menor + maior) / 2.0;
        if no_eixo(curva.x1, curva.x2, meio) < tempo {
            menor = meio;
        } else {
            maior = meio;
        }
    }
    no_eixo(curva.y1, curva.y2, (menor + maior) / 2.0)
}

fn no_eixo(primeiro: f32, segundo: f32, ponto: f32) -> f32 {
    let falta = 1.0 - ponto;
    3.0 * falta * falta * ponto * primeiro
        + 3.0 * falta * ponto * ponto * segundo
        + ponto * ponto * ponto
}

pub(crate) fn entre(inicio: f32, fim: f32, andado: f32) -> f32 {
    let percurso = fim - inicio;
    if andado <= 1.0 {
        return inicio + percurso * andado;
    }
    let passagem = ((andado - 1.0) * percurso.abs()).min(MAIOR_PASSAGEM);
    fim + passagem * percurso.signum()
}

pub(crate) fn trecho(tempo: f32, comeco: f32, fim: f32) -> f32 {
    ((tempo - comeco) / (fim - comeco)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod testes {
    use rookery_tokens::curve;

    use super::*;

    fn pontos(curva: Curve) -> Vec<f32> {
        (0..=100)
            .map(|parte| andado(curva, parte as f32 / 100.0))
            .collect()
    }

    fn maior(curva: Curve) -> f32 {
        pontos(curva).into_iter().fold(0.0, f32::max)
    }

    #[test]
    fn toda_curva_sai_do_zero_e_chega_ao_um() {
        for curva in [
            curve::S,
            curve::EASE_OUT,
            curve::EASE_IN,
            curve::SPRING,
            curve::SPRING_SHORT,
        ] {
            assert_eq!((andado(curva, 0.0), andado(curva, 1.0)), (0.0, 1.0));
            assert_eq!((andado(curva, -1.0), andado(curva, 9.0)), (0.0, 1.0));
        }
    }

    #[test]
    fn freada_corre_no_comeco_e_arrancada_corre_no_fim() {
        assert!(andado(curve::EASE_OUT, 0.25) > 0.6);
        assert!(andado(curve::EASE_IN, 0.75) < 0.4);
        assert!((andado(curve::S, 0.5) - 0.6).abs() < 0.12);
    }

    #[test]
    fn so_as_molas_passam_do_ponto_e_passam_uma_vez() {
        for curva in [curve::S, curve::EASE_OUT, curve::EASE_IN] {
            assert!(maior(curva) <= 1.0);
            assert!(pontos(curva).is_sorted());
        }
        assert!((maior(curve::SPRING) - 1.08).abs() < 0.01);
        assert!((maior(curve::SPRING_SHORT) - 1.03).abs() < 0.015);
        for curva in [curve::SPRING, curve::SPRING_SHORT] {
            let pontos = pontos(curva);
            let viradas = pontos
                .windows(3)
                .filter(|trio| trio[1] > trio[0] && trio[1] >= trio[2])
                .count();
            assert_eq!(viradas, 1);
        }
    }

    #[test]
    fn percurso_longo_passa_no_maximo_doze() {
        assert_eq!(entre(0.0, 100.0, 1.08).round(), 108.0);
        assert_eq!(entre(0.0, 1000.0, 1.08), 1012.0);
        assert_eq!(entre(1000.0, 0.0, 1.08), -12.0);
        assert_eq!(entre(10.0, 20.0, 0.5), 15.0);
    }

    #[test]
    fn trecho_conta_so_a_parte_dele() {
        assert_eq!(trecho(0.1, 0.2, 0.6), 0.0);
        assert!((trecho(0.4, 0.2, 0.6) - 0.5).abs() < 0.001);
        assert_eq!(trecho(0.9, 0.2, 0.6), 1.0);
    }
}
