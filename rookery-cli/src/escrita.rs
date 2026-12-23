pub fn escrever_numero(numero: impl TryInto<u64>) -> String {
    let digitos = numero.try_into().unwrap_or(u64::MAX).to_string();
    let mut escrito = String::new();
    for (posicao, digito) in digitos.chars().enumerate() {
        if posicao > 0 && (digitos.len() - posicao).is_multiple_of(3) {
            escrito.push('.');
        }
        escrito.push(digito);
    }
    escrito
}

pub fn escrever_bytes(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut valor = bytes as f64 / 1000.0;
    let mut unidade = 0;
    while valor >= 999.95 && unidade + 1 < UNIDADES.len() {
        valor /= 1000.0;
        unidade += 1;
    }
    format!("{valor:.1} {}", UNIDADES[unidade]).replace('.', ",")
}

pub fn contar(quantos: usize, um: &str, muitos: &str) -> String {
    let nome = if quantos == 1 { um } else { muitos };
    format!("{} {nome}", escrever_numero(quantos))
}

pub fn tabela(linhas: &[(&str, String)]) -> String {
    let largura = linhas
        .iter()
        .map(|(nome, _)| nome.chars().count())
        .max()
        .unwrap_or(0);
    linhas
        .iter()
        .map(|(nome, valor)| {
            let espaco = " ".repeat(largura - nome.chars().count());
            format!("  {nome}{espaco}  {valor}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numeros_saem_como_se_escreve_em_portugues() {
        assert_eq!(escrever_numero(7_usize), "7");
        assert_eq!(escrever_numero(1_000_usize), "1.000");
        assert_eq!(escrever_numero(1_234_567_u64), "1.234.567");
        assert_eq!(escrever_bytes(999), "999 bytes");
        assert_eq!(escrever_bytes(1_500), "1,5 KB");
        assert_eq!(escrever_bytes(999_960), "1,0 MB");
        assert_eq!(escrever_bytes(12_340_000_000), "12,3 GB");
        assert_eq!(contar(1, "item", "itens"), "1 item");
        assert_eq!(contar(2_000, "item", "itens"), "2.000 itens");
    }

    #[test]
    fn tabela_alinha_mesmo_com_acento() {
        let linhas = [("Mês", "1".to_owned()), ("Itens", "2".to_owned())];
        assert_eq!(tabela(&linhas), "  Mês    1\n  Itens  2");
    }
}
