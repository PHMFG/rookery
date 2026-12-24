use rusqlite::{Connection, OptionalExtension};

use crate::Erro;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Periodo {
    pub inicio: i64,
    pub fim: i64,
}

pub fn dia_escrito(milissegundos: i64) -> Result<String, Erro> {
    let dia = Connection::open_in_memory()?.query_row(
        "SELECT date(?1 / 1000, 'unixepoch', 'localtime')",
        [milissegundos],
        |linha| linha.get(0),
    )?;
    Ok(dia)
}

impl Periodo {
    pub fn ler(escrito: &str) -> Result<Option<Self>, Erro> {
        let (dia, tamanho) = match escrito {
            "hoje" | "today" => ("now".to_owned(), "+1 day"),
            "ontem" | "yesterday" => ("now-1".to_owned(), "+1 day"),
            _ => match escrito.len() {
                4 => (format!("{escrito}-01-01"), "+1 year"),
                7 => (format!("{escrito}-01"), "+1 month"),
                10 => (escrito.to_owned(), "+1 day"),
                _ => return Ok(None),
            },
        };
        let (base, recuo) = match dia.as_str() {
            "now" => ("date('now', 'localtime')", "+0 day"),
            "now-1" => ("date('now', 'localtime')", "-1 day"),
            _ => ("?1", "+0 day"),
        };
        let sql = format!(
            "SELECT unixepoch(dia, 'utc') * 1000, unixepoch(dia, '{tamanho}', 'utc') * 1000 - 1
             FROM (SELECT date({base}, '{recuo}') AS dia, ?1 AS escrito)
             WHERE dia IS NOT NULL AND (escrito = dia OR escrito LIKE 'now%')"
        );
        let periodo = Connection::open_in_memory()?
            .query_row(&sql, [&dia], |linha| {
                Ok(Self {
                    inicio: linha.get(0)?,
                    fim: linha.get(1)?,
                })
            })
            .optional()?;
        Ok(periodo)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const HORA: i64 = 60 * 60 * 1000;

    #[test]
    fn dia_escrito_e_lido_de_volta_e_o_mesmo() {
        for dia in ["2000-02-29", "2026-12-22", "2052-02-29", "2099-12-31"] {
            let periodo = Periodo::ler(dia).unwrap().unwrap();
            assert_eq!(dia_escrito(periodo.inicio).unwrap(), dia);
            assert_eq!(dia_escrito(periodo.fim).unwrap(), dia);
            assert_ne!(dia_escrito(periodo.fim + 1).unwrap(), dia);
        }
    }

    #[test]
    fn mes_e_ano_cobrem_do_primeiro_ao_ultimo_dia() {
        let fevereiro = Periodo::ler("2028-02").unwrap().unwrap();
        assert_eq!(dia_escrito(fevereiro.fim).unwrap(), "2028-02-29");
        let ano = Periodo::ler("2026").unwrap().unwrap();
        assert_eq!(dia_escrito(ano.inicio).unwrap(), "2026-01-01");
        assert_eq!(dia_escrito(ano.fim).unwrap(), "2026-12-31");
    }

    #[test]
    fn hoje_e_ontem_se_encontram() {
        let hoje = Periodo::ler("hoje").unwrap().unwrap();
        let ontem = Periodo::ler("ontem").unwrap().unwrap();
        assert_eq!(ontem.fim + 1, hoje.inicio);
        assert!((23 * HORA..=25 * HORA).contains(&(hoje.fim - hoje.inicio + 1)));
    }

    #[test]
    fn data_que_nao_existe_nao_vira_outra() {
        for escrito in ["2026-02-30", "2026-13", "abcd", "amanhã", "22/12/2026", ""] {
            assert_eq!(Periodo::ler(escrito).unwrap(), None, "{escrito}");
        }
    }
}
