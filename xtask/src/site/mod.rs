mod aparencia;
mod figuras;
mod paginas;

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::guias::{
    COMPLETO, GRUPOS, PRINCIPAL, com_a_lingua_dita, com_linhas_escondidas_a_mostra,
};
use crate::{Resultado, ia, raiz, referencia};

const DESTINO: &str = "target/site";
const PARTES: &str = "docs/site";
const IMAGENS: &str = "docs/publica/imagens";
const CAPA: &str = "docs/marca/capa.png";
const LETRAS: [(&str, &str); 3] = [
    ("rookery-ui/fontes", "Sora-Regular.ttf"),
    ("rookery-ui/fontes", "Sora-SemiBold.ttf"),
    ("terceiros", "LICENSE-sora.txt"),
];
const DO_TEMA: [&str; 3] = ["estilo.css", "movimento.js", "site.js"];
const SEM_USO: [&str; 10] = [
    "book-",
    "clipboard-",
    "css",
    "elasticlunr-",
    "favicon-",
    "fonts",
    "mark-",
    "searcher-",
    "toc-",
    "toc.",
];
const LIVRO: &str = r#"[book]
title = "rookery"
language = "pt-BR"
src = "src"

[build]
build-dir = "livro"
create-missing = false

[output.html]
theme = "tema"
additional-css = ["tema/cores.css", "tema/estilo.css"]
additional-js = ["tema/movimento.js", "tema/site.js"]
site-url = "/rookery/"
no-section-label = true
smart-punctuation = false

[output.html.playground]
runnable = false
copyable = false

[output.html.print]
enable = false
"#;

pub fn montar() -> Resultado<()> {
    let destino = raiz().join(DESTINO);
    if destino.exists() {
        fs::remove_dir_all(&destino)?;
    }
    gravar(&destino.join("book.toml"), LIVRO)?;
    for pagina in paginas::todas()? {
        gravar(&destino.join("src").join(pagina.arquivo), &pagina.texto)?;
    }
    copiar_o_que_nao_e_texto(&destino.join("src"))?;
    escrever_o_tema(&destino.join("tema"))?;
    rodar_o_mdbook(&destino)?;
    let livro = destino.join("livro");
    tirar_o_que_ninguem_usa(&livro)?;
    entregar_aos_agentes(&livro)?;
    println!("{}", livro.join("index.html").display());
    Ok(())
}

pub fn exigir() -> Resultado<()> {
    paginas::todas()?;
    aparencia::pagina_modelo()?;
    Ok(())
}

fn gravar(caminho: &Path, texto: &str) -> Resultado<()> {
    if let Some(pasta) = caminho.parent() {
        fs::create_dir_all(pasta)?;
    }
    fs::write(caminho, texto).map_err(|erro| format!("{}: {erro}", caminho.display()).into())
}

fn copiar(origem: &Path, destino: &Path) -> Resultado<()> {
    if origem.is_dir() {
        fs::create_dir_all(destino)?;
        for entrada in fs::read_dir(origem)? {
            let entrada = entrada?;
            copiar(&entrada.path(), &destino.join(entrada.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(origem, destino)
        .map(|_| ())
        .map_err(|erro| format!("{}: {erro}", origem.display()).into())
}

fn copiar_o_que_nao_e_texto(paginas: &Path) -> Resultado<()> {
    copiar(&raiz().join(IMAGENS), &paginas.join("imagens"))?;
    copiar(&raiz().join(CAPA), &paginas.join("imagens/capa.png"))?;
    copiar(
        &raiz().join(PARTES).join("icone.svg"),
        &paginas.join("icone.svg"),
    )?;
    fs::create_dir_all(paginas.join("fontes"))?;
    for (pasta, nome) in LETRAS {
        copiar(
            &raiz().join(pasta).join(nome),
            &paginas.join("fontes").join(nome),
        )?;
    }
    Ok(())
}

fn escrever_o_tema(tema: &Path) -> Resultado<()> {
    gravar(&tema.join("index.hbs"), &aparencia::pagina_modelo()?)?;
    gravar(&tema.join("cores.css"), &aparencia::cores())?;
    for nome in DO_TEMA {
        copiar(&raiz().join(PARTES).join(nome), &tema.join(nome))?;
    }
    Ok(())
}

fn rodar_o_mdbook(destino: &Path) -> Resultado<()> {
    let saida = Command::new("mdbook")
        .arg("build")
        .arg(destino)
        .output()
        .map_err(|erro| {
            format!("mdbook: {erro}. Para instalar: cargo install mdbook --version 0.5.4 --locked")
        })?;
    let escrito = String::from_utf8_lossy(&saida.stderr).into_owned();
    if saida.status.success() && !escrito.contains("WARN") && !escrito.contains("ERROR") {
        Ok(())
    } else {
        Err(escrito.into())
    }
}

fn tirar_o_que_ninguem_usa(livro: &Path) -> Resultado<()> {
    for entrada in fs::read_dir(livro)? {
        let caminho = entrada?.path();
        let nome = caminho
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if caminho.is_dir() && SEM_USO.contains(&nome.as_str()) {
            fs::remove_dir_all(&caminho)?;
        } else if caminho.is_file()
            && (nome.ends_with(".css") || SEM_USO.iter().any(|sobra| nome.starts_with(sobra)))
        {
            fs::remove_file(&caminho)?;
        }
    }
    Ok(())
}

fn entregar_aos_agentes(livro: &Path) -> Resultado<()> {
    copiar(
        &raiz().join(ia::PASTA).join("SKILL.md"),
        &livro.join("SKILL.md"),
    )?;
    copiar(
        &raiz().join(ia::PASTA).join("llms.txt"),
        &livro.join("llms.txt"),
    )?;
    let com_ia = livro.join("ia.html");
    let pagina = fs::read_to_string(&com_ia)?.replace("\"SKILL.html\"", "\"SKILL.md\"");
    gravar(&com_ia, &pagina)?;
    let guias = GRUPOS.iter().flat_map(|grupo| grupo.guias);
    for guia in guias.chain([&PRINCIPAL, &COMPLETO]) {
        let texto = com_a_lingua_dita(&com_linhas_escondidas_a_mostra(&guia.texto()?));
        let caminho = livro.join("guias").join(format!("{}.md", guia.arquivo));
        gravar(&caminho, &texto)?;
    }
    for referencia in referencia::todas()? {
        let caminho = livro.join("guias/referencia").join(referencia.arquivo);
        gravar(&caminho, &referencia.texto)?;
    }
    Ok(())
}
