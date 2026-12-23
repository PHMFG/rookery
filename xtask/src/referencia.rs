use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::documentacao::{Dono, dono_do_bloco, primeiro_nome, publicados};
use crate::guias::GRUPOS;
use crate::{Resultado, listar_rust, raiz};

pub const PASTA: &str = "docs/publica/referencia";
const AVISOS_DE_FORA: [&str; 6] = [
    "EventEmitter<",
    "Default for",
    "Focusable for",
    "From<",
    "FromStr for",
    "Display for",
];
const LISTA_DE_ICONES: &str = "icones! {";
const REPASSE: &str = "    pub use ";
const MODELO_DE_TIPOS: &str = "    ($nome:ident) => {";

pub struct Referencia {
    pub arquivo: String,
    pub texto: String,
}

pub fn todas() -> Resultado<Vec<Referencia>> {
    let juntos = fs::read_to_string(raiz().join("rookery/src/lib.rs"))?;
    let mut referencias = Vec::new();
    for guia in GRUPOS.iter().flat_map(|grupo| grupo.guias) {
        let pacote = raiz().join(format!("rookery-{}", guia.arquivo));
        if pacote.join("src/lib.rs").is_file() {
            referencias.push(Referencia {
                arquivo: format!("{}.md", guia.arquivo),
                texto: escrever(guia.arquivo, &juntos, &itens_do_pacote(&pacote)?),
            });
        }
    }
    Ok(referencias)
}

fn escrever(pacote: &str, juntos: &str, itens: &BTreeMap<String, Vec<String>>) -> String {
    let caminho = if juntos.contains(&format!(" as {pacote};")) {
        format!("rookery::{pacote}")
    } else {
        format!("rookery_{pacote}")
    };
    let mut texto = format!(
        "Os nomes e os tipos de `{caminho}`, tirados do código. O guia `{pacote}.md` explica como usar.\n\nEm um `trait`, a função com `{{ .. }}` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.\n\n```rust,ignore\n"
    );
    let partes: Vec<String> = itens.values().map(|partes| partes.join("\n")).collect();
    texto.push_str(&partes.join("\n\n"));
    texto.push_str("\n```\n");
    texto
}

fn itens_do_pacote(pacote: &Path) -> Resultado<BTreeMap<String, Vec<String>>> {
    let publicos = publicados(&fs::read_to_string(pacote.join("src/lib.rs"))?);
    let mut arquivos = Vec::new();
    listar_rust(&pacote.join("src"), &mut arquivos)?;
    arquivos.sort();
    let mut itens = BTreeMap::new();
    for arquivo in arquivos {
        juntar_itens(&fs::read_to_string(arquivo)?, &publicos, &mut itens);
    }
    Ok(itens)
}

fn juntar_itens(
    codigo: &str,
    publicos: &std::collections::BTreeSet<String>,
    itens: &mut BTreeMap<String, Vec<String>>,
) {
    let codigo = codigo
        .split("\n#[cfg(test)]\nmod ")
        .next()
        .unwrap_or(codigo);
    let codigo = com_os_modelos_abertos(codigo);
    let linhas: Vec<&str> = codigo.lines().collect();
    for (posicao, linha) in linhas.iter().enumerate() {
        if *linha == LISTA_DE_ICONES {
            guardar(itens, "Icone", icones(&linhas[posicao + 1..]));
        } else if let Some(nome) = nome_do_item(linha)
            && publicos.contains(nome)
        {
            let derivados = derivados(&linhas[..posicao]);
            guardar(
                itens,
                nome,
                format!("{derivados}{}", declaracao(&linhas[posicao..])),
            );
        } else if linha.starts_with("impl")
            && let Some(dono) = nome_do_dono(linha)
            && publicos.contains(dono)
        {
            let resumo = if linha.contains(" for ") {
                aviso_de_fora(linha)
            } else if dono_do_bloco(linha, publicos) == Dono::Publico {
                metodos(&linhas[posicao..])
            } else {
                None
            };
            if let Some(resumo) = resumo {
                guardar(itens, dono, resumo);
            }
        }
    }
}

fn guardar(itens: &mut BTreeMap<String, Vec<String>>, nome: &str, texto: String) {
    itens.entry(nome.to_owned()).or_default().push(texto);
}

fn nome_do_item(linha: &str) -> Option<&str> {
    let resto = linha.strip_prefix("pub ")?;
    let resto = resto.strip_prefix("const fn ").unwrap_or(resto);
    [
        "enum ", "struct ", "trait ", "type ", "mod ", "fn ", "const ",
    ]
    .iter()
    .find_map(|tipo| resto.strip_prefix(tipo))
    .map(primeiro_nome)
}

fn nome_do_dono(linha: &str) -> Option<&str> {
    let alvo = match linha.split_once(" for ") {
        Some((_, alvo)) => alvo,
        None => match linha.strip_prefix("impl<") {
            Some(resto) => resto.split_once("> ")?.1,
            None => linha.strip_prefix("impl ")?,
        },
    };
    Some(primeiro_nome(alvo)).filter(|nome| !nome.is_empty())
}

fn com_os_modelos_abertos(codigo: &str) -> String {
    let Some((antes, resto)) = codigo.split_once(MODELO_DE_TIPOS) else {
        return codigo.to_owned();
    };
    let Some((modelo, depois)) = resto.split_once("\n    };\n}\n") else {
        return codigo.to_owned();
    };
    let nome_do_modelo = antes
        .rsplit("macro_rules! ")
        .next()
        .map(primeiro_nome)
        .unwrap_or_default();
    let modelo = modelo.replace("\n        ", "\n");
    let mut aberto = String::new();
    for linha in depois.lines() {
        let tipo = linha
            .strip_prefix(&format!("{nome_do_modelo}!("))
            .and_then(|resto| resto.strip_suffix(");"));
        match tipo {
            Some(tipo) => aberto.push_str(&modelo.replace("$nome", tipo)),
            None => aberto.push_str(linha),
        }
        aberto.push('\n');
    }
    aberto
}

fn derivados(antes: &[&str]) -> String {
    let atributos = antes
        .iter()
        .rposition(|linha| linha.is_empty() || linha.starts_with('}'))
        .map_or(antes, |fim| &antes[fim + 1..]);
    let juntos: String = atributos.iter().map(|linha| linha.trim()).collect();
    juntos
        .split_once("#[derive(")
        .and_then(|(_, resto)| resto.split_once(")]"))
        .map(|(nomes, _)| {
            let nomes: Vec<&str> = nomes
                .split(',')
                .map(str::trim)
                .filter(|nome| !nome.is_empty())
                .collect();
            format!("#[derive({})]\n", nomes.join(", "))
        })
        .unwrap_or_default()
}

fn declaracao(linhas: &[&str]) -> String {
    let primeira = linhas[0];
    if primeira.contains(" fn ") {
        return assinatura(linhas);
    }
    if primeira.ends_with(';') || primeira.ends_with('}') {
        return primeira.to_owned();
    }
    let corpo: Vec<&str> = linhas[1..]
        .iter()
        .take_while(|linha| !linha.starts_with(['}', ')']))
        .copied()
        .collect();
    if primeira.starts_with("pub mod") {
        let mut dentro = acoes(&corpo);
        let medidas = so_publicos(&corpo).into_iter();
        dentro.extend(
            medidas
                .filter(|linha| !linha.starts_with(REPASSE))
                .map(str::to_owned),
        );
        return format!("{primeira}\n{}\n}}", dentro.join("\n"));
    }
    let visiveis = if primeira.starts_with("pub enum") {
        corpo
    } else if primeira.starts_with("pub trait") {
        return format!("{primeira}\n{}\n}}", contrato(&corpo).join("\n"));
    } else {
        so_publicos(&corpo)
    };
    if visiveis.is_empty() {
        return format!("{} {{ .. }}", primeira.trim_end_matches([' ', '{', '(']));
    }
    format!("{primeira}\n{}\n}}", visiveis.join("\n"))
}

fn acoes(corpo: &[&str]) -> Vec<String> {
    corpo
        .iter()
        .filter(|linha| linha.starts_with(REPASSE))
        .filter_map(|linha| linha.rsplit("::").next())
        .flat_map(|nomes| nomes.split(','))
        .map(|nome| nome.trim_matches([' ', '{', '}', ';']))
        .filter(|nome| !nome.is_empty())
        .map(|nome| format!("    pub struct {nome};"))
        .collect()
}

fn so_publicos<'a>(corpo: &[&'a str]) -> Vec<&'a str> {
    corpo
        .iter()
        .filter(|linha| linha.starts_with("    pub "))
        .copied()
        .collect()
}

fn metodos(linhas: &[&str]) -> Option<String> {
    let corpo: Vec<&str> = linhas[1..]
        .iter()
        .take_while(|linha| !linha.starts_with('}'))
        .copied()
        .collect();
    let mut partes: Vec<String> = corpo
        .iter()
        .filter(|linha| linha.starts_with("    pub const ") && linha.ends_with(';'))
        .map(|linha| (*linha).to_owned())
        .collect();
    partes.extend(assinaturas(&corpo, "    pub fn "));
    partes.extend(assinaturas(&corpo, "    pub const fn "));
    (!partes.is_empty()).then(|| format!("{}\n{}\n}}", linhas[0], partes.join("\n")))
}

fn assinaturas(corpo: &[&str], comeco: &str) -> Vec<String> {
    corpo
        .iter()
        .enumerate()
        .filter(|(_, linha)| linha.starts_with(comeco))
        .map(|(posicao, _)| format!("    {}", assinatura(&corpo[posicao..])))
        .collect()
}

fn contrato(corpo: &[&str]) -> Vec<String> {
    corpo
        .iter()
        .enumerate()
        .filter(|(_, linha)| linha.starts_with("    fn "))
        .map(|(posicao, _)| {
            let inteira = assinatura(&corpo[posicao..]);
            let ja_pronta = corpo[posicao..]
                .iter()
                .find(|linha| linha.ends_with(['{', ';']))
                .is_some_and(|fim| fim.ends_with('{'));
            match inteira.strip_suffix(';').filter(|_| ja_pronta) {
                Some(sem_fim) => format!("    {sem_fim} {{ .. }}"),
                None => format!("    {inteira}"),
            }
        })
        .collect()
}

fn assinatura(linhas: &[&str]) -> String {
    let mut inteira = String::new();
    for linha in linhas {
        let pedaco = linha.trim();
        let cola = inteira.is_empty() || inteira.ends_with('(') || pedaco.starts_with([')', '>']);
        if !cola {
            inteira.push(' ');
        }
        inteira.push_str(pedaco);
        if pedaco.ends_with('{') || pedaco.ends_with(';') {
            break;
        }
    }
    let inteira = inteira.trim_end_matches(['{', ';', ' ', ',']);
    format!("{};", inteira.replace(",)", ")"))
}

fn aviso_de_fora(linha: &str) -> Option<String> {
    AVISOS_DE_FORA
        .iter()
        .any(|aviso| linha.contains(aviso))
        .then(|| format!("{} {{}}", linha.trim_end_matches([' ', '{', '}'])))
}

fn icones(linhas: &[&str]) -> String {
    let nomes: Vec<&str> = linhas
        .iter()
        .take_while(|linha| !linha.starts_with('}'))
        .map(|linha| primeiro_nome(linha.trim()))
        .collect();
    let fileiras: Vec<String> = nomes
        .chunks(8)
        .map(|fileira| format!("    {},", fileira.join(", ")))
        .collect();
    format!(
        "pub enum Icone {{\n{}\n    Proprio(&'static [u8]),\n}}",
        fileiras.join("\n")
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    const CODIGO: &str = "pub enum Legenda {\n    Oculta,\n    Visivel,\n}\n\n\
        pub struct Mosaico {\n    pub vao: f32,\n    dentro: u8,\n}\n\n\
        pub struct Fechado {\n    dentro: u8,\n}\n\n\
        impl EventEmitter<Escolheu> for Mosaico {}\n\n\
        impl Clone for Mosaico {\n    fn clone(&self) -> Self {\n    }\n}\n\n\
        impl Mosaico {\n    pub const LADO: f32 = 4.0;\n\n    pub fn trocar(\n        &mut self,\n        cx: &mut App,\n    ) -> bool {\n        true\n    }\n\n    fn escondida(&self) {}\n}\n\n\
        pub(crate) fn de_dentro() {}\n\n\
        pub fn iniciar(cx: &mut App) -> Result<(), Erro> {\n}\n\n\
        #[cfg(test)]\nmod testes {\n}\npub fn iniciar() {}\n";

    fn itens() -> BTreeMap<String, Vec<String>> {
        let publicos = publicados("pub use a::{Legenda, Mosaico, Fechado, iniciar};");
        let mut itens = BTreeMap::new();
        juntar_itens(CODIGO, &publicos, &mut itens);
        itens
    }

    #[test]
    fn enum_sai_com_todas_as_variantes() {
        assert_eq!(
            itens()["Legenda"],
            ["pub enum Legenda {\n    Oculta,\n    Visivel,\n}"]
        );
    }

    #[test]
    fn so_o_que_e_publico_aparece() {
        assert_eq!(
            itens()["Mosaico"],
            [
                "pub struct Mosaico {\n    pub vao: f32,\n}",
                "impl EventEmitter<Escolheu> for Mosaico {}",
                "impl Mosaico {\n    pub const LADO: f32 = 4.0;\n    pub fn trocar(&mut self, cx: &mut App) -> bool;\n}",
            ]
        );
        assert_eq!(itens()["Fechado"], ["pub struct Fechado { .. }"]);
    }

    #[test]
    fn funcao_solta_sai_so_com_a_assinatura() {
        assert_eq!(
            itens()["iniciar"],
            ["pub fn iniciar(cx: &mut App) -> Result<(), Erro>;"]
        );
    }

    #[test]
    fn contrato_diz_o_que_ja_vem_pronto() {
        let publicos = publicados("pub use acervo::Acervo;");
        let mut itens = BTreeMap::new();
        juntar_itens(
            "pub trait Acervo {\n    fn total(&self) -> usize;\n    fn nome(&self) -> String {\n        String::new()\n    }\n}\n",
            &publicos,
            &mut itens,
        );
        assert_eq!(
            itens["Acervo"],
            [
                "pub trait Acervo {\n    fn total(&self) -> usize;\n    fn nome(&self) -> String { .. }\n}"
            ]
        );
    }

    #[test]
    fn lista_de_icones_vira_enum() {
        let publicos = publicados("pub use icone::Icone;");
        let mut itens = BTreeMap::new();
        juntar_itens(
            "icones! {\n    Mais => \"mais\",\n    Menos => \"menos\",\n}\n",
            &publicos,
            &mut itens,
        );
        assert!(itens["Icone"][0].contains("    Mais, Menos,\n"));
    }

    fn escritos(codigo: &str, publicos: &str) -> BTreeMap<String, Vec<String>> {
        let mut itens = BTreeMap::new();
        juntar_itens(codigo, &publicados(publicos), &mut itens);
        itens
    }

    #[test]
    fn o_que_o_tipo_ja_sabe_fazer_aparece() {
        let codigo =
            "#[derive(\n    Clone, Copy,\n)]\n#[serde(transparent)]\npub struct Ordem(u32);\n";
        assert_eq!(
            escritos(codigo, "pub use a::Ordem;")["Ordem"],
            ["#[derive(Clone, Copy)]\npub struct Ordem(u32);"]
        );
    }

    #[test]
    fn tipo_feito_por_modelo_aparece_com_as_funcoes() {
        let codigo = "macro_rules! identificador {\n    ($nome:ident) => {\n        pub struct $nome(Uuid);\n\n        impl $nome {\n            pub fn bytes(self) -> [u8; 16] {\n            }\n        }\n    };\n}\n\nidentificador!(ItemId);\n";
        assert_eq!(
            escritos(codigo, "pub use a::ItemId;")["ItemId"],
            [
                "pub struct ItemId(Uuid);",
                "impl ItemId {\n    pub fn bytes(self) -> [u8; 16];\n}"
            ]
        );
    }

    #[test]
    fn as_acoes_do_teclado_aparecem_uma_a_uma() {
        let codigo = "pub mod acoes {\n    pub use crate::busca::Procurar;\n    pub use crate::editor::{Colar, Copiar};\n}\n";
        assert_eq!(
            escritos(codigo, codigo)["acoes"],
            [
                "pub mod acoes {\n    pub struct Procurar;\n    pub struct Colar;\n    pub struct Copiar;\n}"
            ]
        );
    }

    #[test]
    fn as_medidas_de_um_modulo_saem_inteiras() {
        let codigo = "pub mod curva {\n    use super::Curva;\n\n    pub const S: Curva = nova(0.5, 1.0);\n}\n";
        assert_eq!(
            escritos(codigo, codigo)["curva"],
            ["pub mod curva {\n    pub const S: Curva = nova(0.5, 1.0);\n}"]
        );
    }
}
