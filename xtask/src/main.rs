mod assinatura;
mod documentacao;
mod guias;
mod ia;
mod referencia;
mod site;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const REPOSITORIO: &str = "https://github.com/PHMFG/rookery";
const APPS: [&str; 2] = ["magpie", "weaver"];
const PACOTE_COM_UNSAFE: &str = "rookery-macos";
const REGRAS_DE_TODOS: &str = "[lints]\nworkspace = true";
const QUEDAS: &str = "1000";
const PASTAS_IGNORADAS: [&str; 3] = ["target", "terceiros", ".git"];

type Resultado<T> = Result<T, Box<dyn Error>>;

struct Comentario {
    linha: usize,
    texto: String,
}

fn main() -> ExitCode {
    let comando = std::env::args().nth(1).unwrap_or_default();
    let argumentos: Vec<String> = std::env::args().skip(2).collect();
    let resultado = match comando.as_str() {
        "comentarios" => recusar_comentarios(),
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
    dizer_o_que_verifica()?;
    recusar_comentarios()?;
    recusar_nomes_de_app()?;
    recusar_unsafe_fora_do_lugar()?;
    documentacao::exigir()?;
    ia::exigir()?;
    site::exigir()?;
    cargo(&["fmt", "--all", "--check"])?;
    cargo(&[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ])?;
    cargo(&[
        "clippy",
        "--package",
        "rookery-indexer",
        "--no-default-features",
        "--",
        "-D",
        "warnings",
    ])?;
    cargo(&["test", "--workspace"])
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
    println!("cargo {}", argumentos.join(" "));
    let situacao = Command::new("cargo")
        .args(argumentos)
        .current_dir(raiz())
        .status()?;
    if situacao.success() {
        Ok(())
    } else {
        Err(format!("falhou: cargo {}", argumentos.join(" ")).into())
    }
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
    std::env::var_os("CARGO_MANIFEST_DIR")
        .as_ref()
        .and_then(|xtask| Path::new(xtask).parent())
        .map(Path::to_path_buf)
        .expect("o xtask roda por `cargo xtask`, que diz em que pasta ele está")
}

fn dizer_o_que_verifica() -> Resultado<()> {
    let git = |argumentos: &[&str]| -> Resultado<String> {
        let saida = Command::new("git")
            .args(argumentos)
            .current_dir(raiz())
            .output()?;
        Ok(String::from_utf8_lossy(&saida.stdout).trim().to_owned())
    };
    let commit = git(&["log", "-1", "--format=%h %s"])?;
    let pendente = if git(&["status", "--short"])?.is_empty() {
        ""
    } else {
        "\ncom mudanças fora do commit"
    };
    println!("Verificando {}\n{commit}{pendente}", raiz().display());
    Ok(())
}

fn recusar_comentarios() -> Resultado<()> {
    let mut arquivos = Vec::new();
    listar_rust(&raiz(), &mut arquivos)?;
    let mut total = 0;
    for arquivo in &arquivos {
        for comentario in comentarios(&fs::read_to_string(arquivo)?) {
            total += 1;
            eprintln!(
                "{}:{}: {}",
                arquivo.display(),
                comentario.linha,
                comentario.texto
            );
        }
    }
    if total == 0 {
        Ok(())
    } else {
        Err(format!("{total} comentário(s) no código").into())
    }
}

fn recusar_nomes_de_app() -> Resultado<()> {
    let mut faltas = Vec::new();
    for entrada in fs::read_dir(raiz())? {
        let pacote = entrada?;
        if !pacote.file_name().to_string_lossy().starts_with("rookery") {
            continue;
        }
        let mut arquivos = Vec::new();
        listar_rust(&pacote.path(), &mut arquivos)?;
        for arquivo in arquivos {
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

fn listar_rust(pasta: &Path, arquivos: &mut Vec<PathBuf>) -> Resultado<()> {
    for entrada in fs::read_dir(pasta)? {
        let entrada = entrada?;
        let caminho = entrada.path();
        let nome = entrada.file_name();
        if entrada.file_type()?.is_dir() {
            if !PASTAS_IGNORADAS.iter().any(|ignorada| nome == *ignorada) {
                listar_rust(&caminho, arquivos)?;
            }
        } else if caminho.extension().is_some_and(|extensao| extensao == "rs") {
            arquivos.push(caminho);
        }
    }
    Ok(())
}

fn comentarios(codigo: &str) -> Vec<Comentario> {
    let bytes = codigo.as_bytes();
    let mut posicao = 0;
    let mut encontrados = Vec::new();
    while posicao < bytes.len() {
        let resto = &bytes[posicao..];
        let tamanho = match resto {
            [b'/', b'/', ..] => ate_o_fim_da_linha(resto),
            [b'/', b'*', ..] => bloco(resto),
            [b'"', ..] => texto_entre(resto, b'"'),
            [b'\'', ..] => letra_ou_tempo_de_vida(resto),
            [b'r', b'"' | b'#', ..] => texto_cru(resto),
            _ => 1,
        };
        if resto.starts_with(b"//") || resto.starts_with(b"/*") {
            encontrados.push(Comentario {
                linha: codigo[..posicao].matches('\n').count() + 1,
                texto: codigo[posicao..posicao + tamanho]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            });
        }
        posicao += tamanho;
    }
    encontrados
}

fn ate_o_fim_da_linha(resto: &[u8]) -> usize {
    resto
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(resto.len())
}

fn bloco(resto: &[u8]) -> usize {
    let mut profundidade = 0;
    let mut posicao = 0;
    while posicao < resto.len() {
        if resto[posicao..].starts_with(b"/*") {
            profundidade += 1;
            posicao += 2;
        } else if resto[posicao..].starts_with(b"*/") {
            profundidade -= 1;
            posicao += 2;
            if profundidade == 0 {
                return posicao;
            }
        } else {
            posicao += 1;
        }
    }
    resto.len()
}

fn texto_entre(resto: &[u8], aspas: u8) -> usize {
    let mut posicao = 1;
    while posicao < resto.len() {
        match resto[posicao] {
            b'\\' => posicao += 2,
            byte if byte == aspas => return posicao + 1,
            _ => posicao += 1,
        }
    }
    resto.len()
}

fn letra_ou_tempo_de_vida(resto: &[u8]) -> usize {
    if resto.get(1) == Some(&b'\\') {
        return texto_entre(resto, b'\'');
    }
    let maior_letra = resto.len().min(6);
    (2..maior_letra)
        .find(|posicao| resto[*posicao] == b'\'')
        .filter(|fim| std::str::from_utf8(&resto[1..*fim]).is_ok_and(|s| s.chars().count() == 1))
        .map_or(1, |fim| fim + 1)
}

fn texto_cru(resto: &[u8]) -> usize {
    let cercas = resto[1..].iter().take_while(|byte| **byte == b'#').count();
    if resto.get(1 + cercas) != Some(&b'"') {
        return 1;
    }
    let inicio = cercas + 2;
    let mut fecho = vec![b'"'];
    fecho.resize(cercas + 1, b'#');
    resto[inicio..]
        .windows(fecho.len())
        .position(|janela| janela == fecho)
        .map_or(resto.len(), |fim| inicio + fim + fecho.len())
}

#[cfg(test)]
mod testes {
    use super::{comentarios, linhas_com_nome_de_app};

    fn linhas(codigo: &str) -> Vec<usize> {
        comentarios(codigo).iter().map(|c| c.linha).collect()
    }

    #[test]
    fn nome_de_app_no_codigo_e_encontrado() {
        let codigo = "fn a() {}\nconst B: &str = \"Magpie\";\nfn weaver() {}\n";
        assert_eq!(linhas_com_nome_de_app(codigo), [2, 3]);
        assert!(linhas_com_nome_de_app("fn galeria() {}").is_empty());
    }

    #[test]
    fn encontra_os_quatro_tipos_de_comentario() {
        let codigo = "//! a\n/// b\nfn f() {}\n// c\nfn g() { /* d */ }\n";
        assert_eq!(linhas(codigo), [1, 2, 4, 5]);
    }

    #[test]
    fn endereco_dentro_de_texto_nao_e_comentario() {
        let codigo = "const A: &str = \"https://exemplo.com\";\nconst B: &str = r#\"/* x */\"#;\n";
        assert!(linhas(codigo).is_empty());
    }

    #[test]
    fn documentacao_em_arquivo_separado_e_aceita() {
        let codigo = "#[doc = include_str!(\"../a.md\")]\npub fn f() {}\n";
        assert!(linhas(codigo).is_empty());
    }

    #[test]
    fn letras_e_tempos_de_vida_nao_confundem_a_leitura() {
        let codigo = "fn f<'a>(x: &'a str) -> char { '\"' }\nconst B: char = '\\'';\nconst E: char = 'é';\n// aqui\n";
        assert_eq!(linhas(codigo), [4]);
    }

    #[test]
    fn bloco_dentro_de_bloco_conta_uma_vez() {
        let codigo = "/* a /* b */ c */\nfn f() {}\n// d\n";
        assert_eq!(linhas(codigo), [1, 3]);
    }
}
