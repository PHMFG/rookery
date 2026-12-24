const NEGACAO: char = '-';
const ASPAS: char = '"';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pedaco {
    pub escrito: String,
    pub negado: bool,
    pub chave: Option<String>,
    pub valor: String,
    pub entre_aspas: bool,
}

pub(crate) fn cortar(escrito: &str) -> Vec<Pedaco> {
    let mut pedacos = Vec::new();
    let mut atual = String::new();
    let mut dentro_de_aspas = false;
    for letra in escrito.chars().map(endireitar) {
        if letra == ASPAS {
            dentro_de_aspas = !dentro_de_aspas;
        }
        if letra.is_whitespace() && !dentro_de_aspas {
            pedacos.extend(entender(&std::mem::take(&mut atual)));
        } else {
            atual.push(letra);
        }
    }
    pedacos.extend(entender(&atual));
    pedacos
}

const fn endireitar(letra: char) -> char {
    match letra {
        '“' | '”' | '„' => ASPAS,
        letra => letra,
    }
}

fn entender(escrito: &str) -> Option<Pedaco> {
    let (negado, resto) = match escrito.strip_prefix(NEGACAO) {
        Some(resto) if !resto.is_empty() => (true, resto),
        _ => (false, escrito),
    };
    let fim_da_chave = resto
        .find([':', ASPAS])
        .filter(|fim| *fim > 0 && resto[*fim..].starts_with(':'));
    let (chave, valor) = match fim_da_chave {
        Some(fim) => (Some(resto[..fim].to_owned()), &resto[fim + 1..]),
        None => (None, resto),
    };
    let limpo: String = valor.chars().filter(|letra| *letra != ASPAS).collect();
    if limpo.trim().is_empty() && chave.is_none() {
        return None;
    }
    Some(Pedaco {
        escrito: escrito.to_owned(),
        negado,
        chave,
        entre_aspas: valor.starts_with(ASPAS),
        valor: limpo.trim().to_owned(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn resumo(escrito: &str) -> Vec<(bool, Option<String>, String)> {
        cortar(escrito)
            .into_iter()
            .map(|pedaco| (pedaco.negado, pedaco.chave, pedaco.valor))
            .collect()
    }

    #[test]
    fn aspas_juntam_e_o_sinal_nega() {
        assert_eq!(
            resumo(r#"gato -tag:"arte de rua" "céu azul" -"não isto""#),
            [
                (false, None, "gato".into()),
                (true, Some("tag".into()), "arte de rua".into()),
                (false, None, "céu azul".into()),
                (true, None, "não isto".into()),
            ]
        );
    }

    #[test]
    fn aspas_curvas_do_mac_valem_o_mesmo() {
        assert_eq!(resumo("tag:“arte de rua”"), resumo(r#"tag:"arte de rua""#));
    }

    #[test]
    fn escrita_pela_metade_nao_atrapalha() {
        assert_eq!(resumo("  "), []);
        assert_eq!(resumo("-"), [(false, None, "-".into())]);
        assert_eq!(resumo("\"gato pre"), [(false, None, "gato pre".into())]);
        assert_eq!(resumo("tag:"), [(false, Some("tag".into()), String::new())]);
        assert_eq!(resumo(":x"), [(false, None, ":x".into())]);
        assert_eq!(resumo("\"a:b\""), [(false, None, "a:b".into())]);
    }
}
