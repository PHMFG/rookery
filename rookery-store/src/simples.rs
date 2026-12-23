use std::cmp::Ordering;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub fn simplificar(texto: &str) -> String {
    letras_simples(texto).collect()
}

fn letras_simples(texto: &str) -> impl Iterator<Item = char> {
    texto
        .nfd()
        .filter(|letra| !is_combining_mark(*letra))
        .flat_map(char::to_lowercase)
}

pub(crate) fn arrumar(texto: &str) -> String {
    let palavras: Vec<&str> = texto.split_whitespace().collect();
    palavras.join(" ").nfc().collect()
}

pub(crate) fn comparar_nomes(um: &str, outro: &str) -> Ordering {
    let iguais = um
        .bytes()
        .zip(outro.bytes())
        .take_while(|(um, outro)| um.is_ascii() && um.eq_ignore_ascii_case(outro))
        .count();
    let (um, outro) = (&um[iguais..], &outro[iguais..]);
    match (um.bytes().next(), outro.bytes().next()) {
        (Some(um), Some(outro)) if um.is_ascii() && outro.is_ascii() => {
            um.to_ascii_lowercase().cmp(&outro.to_ascii_lowercase())
        }
        _ => letras_simples(um).cmp(letras_simples(outro)),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acento_e_maiuscula_nao_atrapalham_a_busca() {
        assert_eq!(simplificar("Ação do GATO"), "acao do gato");
    }

    #[test]
    fn acento_nao_manda_o_nome_para_o_fim_da_lista() {
        let mut nomes = ["zebra", "Água", "gato", "aba", "Éter", "GATA"];
        nomes.sort_by(|um, outro| comparar_nomes(um, outro));
        assert_eq!(nomes, ["aba", "Água", "Éter", "GATA", "gato", "zebra"]);
    }

    #[test]
    fn nome_vindo_do_finder_e_igual_ao_digitado() {
        assert_eq!(simplificar("ac\u{327}a\u{303}o"), simplificar("ação"));
        assert_eq!(arrumar("  ac\u{327}a\u{303}o   rara "), "ação rara");
    }
}
