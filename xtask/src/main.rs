mod assinatura;
mod documentacao;
mod guias;
mod ia;
mod referencia;
mod site;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use workspace_checks::{
    Checked as Resultado, announce, lint_and_test, reject_comments, rust_files,
};

const REPOSITORIO: &str = "https://github.com/PHMFG/rookery";
const APPS: [&str; 2] = ["magpie", "weaver"];
const PACOTE_COM_UNSAFE: &str = "rookery-macos";
const REGRAS_DE_TODOS: &str = "[lints]\nworkspace = true";
const QUEDAS: &str = "1000";

fn main() -> ExitCode {
    let comando = std::env::args().nth(1).unwrap_or_default();
    let argumentos: Vec<String> = std::env::args().skip(2).collect();
    let resultado = match comando.as_str() {
        "comentarios" => reject_comments(&raiz()),
        "documentacao" => documentacao::exigir(),
        "ia" => ia::gerar(),
        "site" => site::montar(),
        "verificar" => verificar(),
        "testar-apps" => testar_apps(),
        "medir" => medir(),
        "quedas" => forcar_quedas(),
        "chave" => assinatura::criar_chave(&argumentos),
        "assinar" => assinatura::assinar(&argumentos),
        _ => Err(
            "use: cargo xtask verificar | comentarios | documentacao | ia | site | testar-apps | medir | quedas | chave | assinar"
                .into(),
        ),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("{erro}");
            ExitCode::FAILURE
        }
    }
}

fn verificar() -> Resultado<()> {
    announce(&raiz())?;
    reject_comments(&raiz())?;
    recusar_nomes_de_app()?;
    recusar_unsafe_fora_do_lugar()?;
    documentacao::exigir()?;
    ia::exigir()?;
    site::exigir()?;
    cargo(&[
        "clippy",
        "--package",
        "rookery-indexer",
        "--no-default-features",
        "--",
        "-D",
        "warnings",
    ])?;
    lint_and_test(&raiz())
}

fn forcar_quedas() -> Resultado<()> {
    rodar(
        Command::new(env!("CARGO"))
            .current_dir(raiz())
            .env("ROOKERY_QUEDAS", QUEDAS)
            .args(["test", "--release", "--package", "rookery-store"])
            .args(["--test", "queda", "--", "--nocapture"]),
    )
}

fn medir() -> Resultado<()> {
    cargo(&["build", "--release", "--package", "galeria"])?;
    let programa = raiz().join("target/release/galeria");
    let oficina = std::env::temp_dir().join("rookery-galeria");
    let biblioteca = oficina.join("biblioteca");
    fs::create_dir_all(&oficina)?;
    rodar(
        Command::new(&programa)
            .arg("--so-criar")
            .arg("--pasta")
            .arg(&biblioteca),
    )?;
    let app = empacotar(&oficina, &programa)?;
    let relato = oficina.join("medicao.txt");
    fs::write(&relato, "")?;
    rodar(
        Command::new("open")
            .args(["-W", "-n", "--stdout"])
            .arg(&relato)
            .arg(&app)
            .args(["--args", "--medir", "--pasta"])
            .arg(&biblioteca),
    )?;
    print!("{}", fs::read_to_string(&relato)?);
    Ok(())
}

fn empacotar(oficina: &Path, programa: &Path) -> Resultado<PathBuf> {
    let app = oficina.join("galeria.app");
    let conteudo = app.join("Contents");
    fs::create_dir_all(conteudo.join("MacOS"))?;
    fs::copy(programa, conteudo.join("MacOS/galeria"))?;
    fs::copy(
        raiz().join("galeria/Info.plist"),
        conteudo.join("Info.plist"),
    )?;
    rodar(
        Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app),
    )?;
    Ok(app)
}

fn rodar(comando: &mut Command) -> Resultado<()> {
    if comando.status()?.success() {
        Ok(())
    } else {
        Err(format!("falhou: {comando:?}").into())
    }
}

fn cargo(argumentos: &[&str]) -> Resultado<()> {
    workspace_checks::cargo(&raiz(), argumentos)
}

fn testar_apps() -> Resultado<()> {
    let trocas = trocas_do_rookery()?;
    let mut falhas = Vec::new();
    for app in APPS {
        let pasta = raiz().join("..").join(app);
        if !pasta.join("Cargo.toml").exists() {
            return Err(format!("não encontrei o {app} ao lado do rookery").into());
        }
        println!("testando {app} com o rookery desta pasta");
        if !testar_com_trocas(&pasta, &trocas)? {
            falhas.push(app);
        }
    }
    if falhas.is_empty() {
        Ok(())
    } else {
        Err(format!("esta mudança quebra: {}", falhas.join(", ")).into())
    }
}

fn trocas_do_rookery() -> Resultado<Vec<String>> {
    let mut trocas = Vec::new();
    for entrada in fs::read_dir(raiz())? {
        let entrada = entrada?;
        let nome = entrada.file_name().to_string_lossy().into_owned();
        if nome.starts_with("rookery") && entrada.path().join("Cargo.toml").exists() {
            let caminho = entrada.path().canonicalize()?;
            trocas.push(format!(
                "patch.'{REPOSITORIO}'.{nome}.path='{}'",
                caminho.display()
            ));
        }
    }
    Ok(trocas)
}

fn testar_com_trocas(pasta: &Path, trocas: &[String]) -> Resultado<bool> {
    let trava = pasta.join("Cargo.lock");
    let original = fs::read(&trava)?;
    let situacao = Command::new("cargo")
        .args(["test", "--workspace"])
        .args(trocas.iter().flat_map(|troca| ["--config", troca]))
        .current_dir(pasta)
        .status();
    fs::write(&trava, original)?;
    Ok(situacao?.success())
}

fn raiz() -> PathBuf {
    workspace_checks::project_root()
        .expect("o xtask roda por `cargo xtask`, que diz em que pasta ele está")
}

fn recusar_nomes_de_app() -> Resultado<()> {
    let mut faltas = Vec::new();
    for entrada in fs::read_dir(raiz())? {
        let pacote = entrada?;
        if !pacote.file_name().to_string_lossy().starts_with("rookery") {
            continue;
        }
        for arquivo in rust_files(&pacote.path())? {
            let codigo = fs::read_to_string(&arquivo)?;
            faltas.extend(
                linhas_com_nome_de_app(&codigo)
                    .into_iter()
                    .map(|linha| format!("{}:{linha}: cita um app", arquivo.display())),
            );
        }
    }
    if faltas.is_empty() {
        Ok(())
    } else {
        Err(faltas.join("\n").into())
    }
}

fn recusar_unsafe_fora_do_lugar() -> Resultado<()> {
    let mut faltas = Vec::new();
    for entrada in fs::read_dir(raiz())? {
        let pacote = entrada?;
        let Ok(manifesto) = fs::read_to_string(pacote.path().join("Cargo.toml")) else {
            continue;
        };
        let nome = pacote.file_name().to_string_lossy().into_owned();
        if nome != PACOTE_COM_UNSAFE && !manifesto.contains(REGRAS_DE_TODOS) {
            faltas.push(format!(
                "{nome}: falta seguir as regras de todos, que proíbem unsafe"
            ));
        }
    }
    if faltas.is_empty() {
        Ok(())
    } else {
        Err(faltas.join("\n").into())
    }
}

fn linhas_com_nome_de_app(codigo: &str) -> Vec<usize> {
    codigo
        .lines()
        .enumerate()
        .filter(|(_, linha)| {
            let linha = linha.to_lowercase();
            APPS.iter().any(|app| linha.contains(app))
        })
        .map(|(posicao, _)| posicao + 1)
        .collect()
}

#[cfg(test)]
mod testes {
    use super::linhas_com_nome_de_app;

    #[test]
    fn nome_de_app_no_codigo_e_encontrado() {
        let codigo = "fn a() {}\nconst B: &str = \"Magpie\";\nfn weaver() {}\n";
        assert_eq!(linhas_com_nome_de_app(codigo), [2, 3]);
        assert!(linhas_com_nome_de_app("fn galeria() {}").is_empty());
    }
}
