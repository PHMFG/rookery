use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Celula {
    pub coluna: usize,
    pub linha: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Faixa {
    pub coluna: usize,
    pub linha: usize,
    pub colunas: usize,
    pub linhas: usize,
}

#[cfg(test)]
fn juntar((colunas, linhas): (usize, usize), acesa: impl Fn(Celula) -> bool) -> Vec<Faixa> {
    juntar_na_janela(0..colunas, 0..linhas, acesa)
}

pub(crate) fn juntar_na_janela(
    colunas: Range<usize>,
    linhas: Range<usize>,
    acesa: impl Fn(Celula) -> bool,
) -> Vec<Faixa> {
    if colunas.is_empty() || linhas.is_empty() {
        return Vec::new();
    }
    let mut prontas = Vec::new();
    let mut abertas: Vec<Faixa> = Vec::new();
    for linha in linhas {
        let mut seguem = Vec::with_capacity(abertas.len());
        let mut acima = abertas.into_iter().peekable();
        for trecho in trechos(colunas.clone(), linha, &acesa) {
            while let Some(passada) = acima.next_if(|faixa| faixa.coluna < trecho.coluna) {
                prontas.push(passada);
            }
            let continua = acima
                .next_if(|faixa| faixa.coluna == trecho.coluna && faixa.colunas == trecho.colunas);
            seguem.push(match continua {
                Some(faixa) => Faixa {
                    linhas: faixa.linhas + 1,
                    ..faixa
                },
                None => trecho,
            });
        }
        prontas.extend(acima);
        abertas = seguem;
    }
    prontas.extend(abertas);
    prontas
}

fn trechos(
    colunas: Range<usize>,
    linha: usize,
    acesa: &impl Fn(Celula) -> bool,
) -> impl Iterator<Item = Faixa> {
    let mut coluna = colunas.start;
    let fim = colunas.end;
    std::iter::from_fn(move || {
        while coluna < fim && !acesa(Celula { coluna, linha }) {
            coluna += 1;
        }
        let inicio = coluna;
        while coluna < fim && acesa(Celula { coluna, linha }) {
            coluna += 1;
        }
        (coluna > inicio).then(|| Faixa {
            coluna: inicio,
            linha,
            colunas: coluna - inicio,
            linhas: 1,
        })
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cobertas(faixas: &[Faixa], celula: Celula) -> usize {
        faixas
            .iter()
            .filter(|faixa| {
                (faixa.coluna..faixa.coluna + faixa.colunas).contains(&celula.coluna)
                    && (faixa.linha..faixa.linha + faixa.linhas).contains(&celula.linha)
            })
            .count()
    }

    #[test]
    fn area_cheia_vira_um_retangulo_so() {
        assert_eq!(
            juntar((320, 200), |_| true),
            [Faixa {
                coluna: 0,
                linha: 0,
                colunas: 320,
                linhas: 200
            }]
        );
        assert!(juntar((320, 200), |_| false).is_empty());
    }

    #[test]
    fn cada_celula_acesa_e_coberta_uma_vez_so() {
        let desenhos: [fn(Celula) -> bool; 4] = [
            |celula| (celula.coluna + celula.linha).is_multiple_of(2),
            |celula| celula.coluna * 3 > celula.linha * 2 && celula.coluna != 5,
            |celula| celula.linha == 3 || celula.coluna == 4,
            |celula| (celula.coluna * 7 + celula.linha * 5) % 11 < 6,
        ];
        for acesa in desenhos {
            let faixas = juntar((13, 9), acesa);
            for linha in 0..9 {
                for coluna in 0..13 {
                    let celula = Celula { coluna, linha };
                    assert_eq!(cobertas(&faixas, celula), usize::from(acesa(celula)));
                }
            }
        }
    }

    #[test]
    fn meia_area_lisa_nao_multiplica_os_retangulos() {
        let faixas = juntar((320, 200), |celula| celula.linha < 100);
        assert_eq!(faixas.len(), 1);
    }
}
