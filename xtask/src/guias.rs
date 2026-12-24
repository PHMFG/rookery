use std::fs;

use crate::{Resultado, raiz};

pub const PASTA: &str = "docs/publica";
const CERCA: &str = "```";
const LINHA_ESCONDIDA: &str = "# ";

pub struct Grupo {
    pub nome: &'static str,
    pub guias: &'static [Guia],
}

#[derive(Clone, Copy)]
pub struct Guia {
    pub arquivo: &'static str,
    pub nome: &'static str,
}

pub const PRINCIPAL: Guia = Guia {
    arquivo: "rookery",
    nome: "Começar um app",
};

pub const COMPLETO: Guia = Guia {
    arquivo: "exemplo",
    nome: "Um app completo",
};

pub const GRUPOS: [Grupo; 3] = [
    Grupo {
        nome: "Interface",
        guias: &[
            Guia {
                arquivo: "ui",
                nome: "Peças",
            },
            Guia {
                arquivo: "tokens",
                nome: "Cores e medidas",
            },
            Guia {
                arquivo: "galeria",
                nome: "Galeria",
            },
        ],
    },
    Grupo {
        nome: "Biblioteca",
        guias: &[
            Guia {
                arquivo: "store",
                nome: "Guardar",
            },
            Guia {
                arquivo: "search",
                nome: "Procurar",
            },
            Guia {
                arquivo: "indexer",
                nome: "Significado",
            },
            Guia {
                arquivo: "preview",
                nome: "Prévias",
            },
        ],
    },
    Grupo {
        nome: "App",
        guias: &[
            TERMINAL,
            TESTES,
            Guia {
                arquivo: "update",
                nome: "Atualização",
            },
            Guia {
                arquivo: "report",
                nome: "Relato de quedas",
            },
            Guia {
                arquivo: "macos",
                nome: "macOS",
            },
        ],
    },
];

impl Guia {
    pub fn texto(&self) -> Resultado<String> {
        let caminho = raiz().join(PASTA).join(format!("{}.md", self.arquivo));
        fs::read_to_string(&caminho).map_err(|erro| format!("{}: {erro}", caminho.display()).into())
    }

    pub fn resumo(&self) -> Resultado<String> {
        Ok(primeiro_paragrafo(&self.texto()?).to_owned())
    }
}

const TESTES: Guia = Guia {
    arquivo: "testes",
    nome: "Testar a tela",
};

const TERMINAL: Guia = Guia {
    arquivo: "cli",
    nome: "Linha de comando",
};

const EXEMPLOS: [(&Guia, &str); 6] = [
    (&PRINCIPAL, "rookery/examples/comecar.rs"),
    (&COMPLETO, "rookery/examples/album.rs"),
    (&TESTES, "rookery/tests/tela.rs"),
    (&TESTES, "rookery/tests/botao_direito.rs"),
    (&TESTES, "rookery/examples/foto.rs"),
    (&TERMINAL, "rookery-cli/examples/estante.rs"),
];

pub fn exigir_exemplos() -> Resultado<()> {
    for (guia, arquivo) in EXEMPLOS {
        if !guia
            .texto()?
            .contains(&fs::read_to_string(raiz().join(arquivo))?)
        {
            return Err(format!(
                "{PASTA}/{}.md: o código do guia não é o de {arquivo}",
                guia.arquivo
            )
            .into());
        }
    }
    Ok(())
}

pub fn exigir_todos() -> Resultado<()> {
    let listados: Vec<&str> = GRUPOS
        .iter()
        .flat_map(|grupo| grupo.guias)
        .chain([&PRINCIPAL, &COMPLETO])
        .map(|guia| guia.arquivo)
        .collect();
    for entrada in fs::read_dir(raiz().join(PASTA))? {
        let caminho = entrada?.path();
        let nome = caminho.file_stem().unwrap_or_default().to_string_lossy();
        if caminho.extension().is_some_and(|fim| fim == "md") && !listados.contains(&&*nome) {
            return Err(format!("{PASTA}/{nome}.md: falta na lista de guias do xtask").into());
        }
    }
    Ok(())
}

pub fn primeiro_paragrafo(texto: &str) -> &str {
    texto.split("\n\n").next().unwrap_or_default().trim()
}

pub fn fora_do_codigo(texto: &str, mut trocar: impl FnMut(&str) -> String) -> String {
    let mut dentro_do_codigo = false;
    let mut saida = String::new();
    for linha in texto.lines() {
        let cerca = linha.starts_with(CERCA);
        if cerca || dentro_do_codigo {
            saida.push_str(linha);
        } else {
            saida.push_str(&trocar(linha));
        }
        dentro_do_codigo ^= cerca;
        saida.push('\n');
    }
    saida
}

pub fn rebaixar_titulos(texto: &str, degraus: usize) -> String {
    fora_do_codigo(texto, |linha| {
        if linha.starts_with('#') {
            format!("{}{linha}", "#".repeat(degraus))
        } else {
            linha.to_owned()
        }
    })
}

pub fn com_a_lingua_dita(texto: &str) -> String {
    trocar_cercas(texto, |marca| match marca {
        "" | "no_run" => "rust".to_owned(),
        outra => outra.to_owned(),
    })
}

fn trocar_cercas(texto: &str, trocar: impl Fn(&str) -> String) -> String {
    let mut dentro_do_codigo = false;
    let mut saida = String::new();
    for linha in texto.lines() {
        if let Some(marca) = linha.strip_prefix(CERCA) {
            dentro_do_codigo = !dentro_do_codigo;
            saida.push_str(CERCA);
            if dentro_do_codigo {
                saida.push_str(&trocar(marca));
            }
        } else {
            saida.push_str(linha);
        }
        saida.push('\n');
    }
    saida
}

pub fn com_linhas_escondidas_a_mostra(texto: &str) -> String {
    let mut codigo = Codigo::Fora;
    let mut saida = String::new();
    for linha in texto.lines() {
        if let Some(marca) = linha.strip_prefix(CERCA) {
            codigo = match (codigo, marca) {
                (Codigo::Fora, "" | "no_run" | "rust") => Codigo::Rust,
                (Codigo::Fora, _) => Codigo::Outro,
                _ => Codigo::Fora,
            };
        }
        let mostrada = match codigo {
            Codigo::Rust => linha.strip_prefix(LINHA_ESCONDIDA).unwrap_or(linha),
            Codigo::Fora | Codigo::Outro => linha,
        };
        saida.push_str(mostrada);
        saida.push('\n');
    }
    saida
}

#[derive(Clone, Copy)]
enum Codigo {
    Fora,
    Rust,
    Outro,
}

#[cfg(test)]
mod testes {
    use super::*;

    const GUIA: &str =
        "Guarda.\n\n# Abrir\n\n```no_run\n# use a::B;\nabrir();\n```\n\n```bash\n# cargo\n```\n";

    #[test]
    fn so_o_titulo_desce_e_a_linha_escondida_fica() {
        let texto = rebaixar_titulos(GUIA, 2);
        assert!(texto.contains("\n### Abrir\n"));
        assert!(texto.contains("\n# use a::B;\n"));
    }

    #[test]
    fn linha_escondida_aparece_sem_a_marca() {
        assert!(com_linhas_escondidas_a_mostra(GUIA).contains("\nuse a::B;\n"));
    }

    #[test]
    fn comentario_do_terminal_nao_e_linha_escondida() {
        assert!(com_linhas_escondidas_a_mostra(GUIA).contains("\n# cargo\n"));
    }

    #[test]
    fn codigo_sem_lingua_e_rust() {
        let texto = com_a_lingua_dita(GUIA);
        assert!(texto.contains("```rust\n# use"));
        assert!(texto.contains("```bash\n"));
        assert_eq!(texto.matches("```\n").count(), 2);
    }

    #[test]
    fn resumo_e_o_primeiro_paragrafo() {
        assert_eq!(primeiro_paragrafo(GUIA), "Guarda.");
    }
}
