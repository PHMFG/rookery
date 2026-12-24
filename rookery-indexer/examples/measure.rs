use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use rookery_indexer::{Cliente, Conteudo, Identidade, NUMEROS, Novo, Onde};
use rusqlite::{Connection, params};

const VETORES: u32 = 100_000;
const CLIENTES: usize = 3;
const DESCANSO: Duration = Duration::from_secs(3);
const ENTRE_PEDIDOS: Duration = Duration::from_millis(37);
const FRASES: [&str; 8] = [
    "gatos",
    "um carro na rua",
    "receita de bolo de chocolate",
    "praia com coqueiros no fim da tarde",
    "programação em rust",
    "cachorro correndo na grama",
    "cartaz de feira de livros",
    "ideias para a sala de casa",
];
const TEXTO: &str = "O gato dorme no sofá enquanto a chuva cai lá fora. ";

type Resultado<T> = Result<T, Box<dyn Error>>;

fn main() -> Resultado<()> {
    let mut argumentos = std::env::args_os().skip(1).map(PathBuf::from);
    let modelo = argumentos
        .next()
        .ok_or("use: medir PASTA_DO_MODELO [PASTA_DE_IMAGENS]")?;
    let imagens = argumentos
        .next()
        .map(listar)
        .transpose()?
        .unwrap_or_default();
    let pasta = tempfile::tempdir()?;
    let biblioteca = pasta.path().canonicalize()?;
    let cliente = || {
        Cliente::novo(&biblioteca, &modelo)
            .com_programa(programa())
            .com_descanso(DESCANSO)
    };

    encher(&cliente(), &biblioteca)?;
    esperar_fechar(&biblioteca)?;
    println!("{VETORES} vetores na biblioteca");

    abrir_com_varios(&cliente)?;
    println!("programas abertos: {}", processos(&biblioteca)?.len());
    println!("memória com o modelo: {}", memoria(&biblioteca)?);

    let cliente = cliente();
    medir_pedidos("pesquisa inteira", 20, &FRASES, |frase| {
        cliente.pesquisar(frase, 50, Onde::EmTudo)?;
        Ok(())
    })?;
    let metade: Vec<Identidade> = (0..VETORES / 2)
        .map(|numero| Identidade::from(u128::from(numero).to_be_bytes()))
        .collect();
    medir_pedidos("pesquisa dentro de metade", 10, &FRASES, |frase| {
        cliente.pesquisar(frase, 50, Onde::Entre(metade.clone()))?;
        Ok(())
    })?;
    medir_pedidos("vetor da frase", 20, &FRASES, |frase| {
        cliente.vetor_da_frase(frase)?;
        Ok(())
    })?;
    medir_pedidos(
        "vetor de um texto comprido",
        5,
        &[TEXTO.repeat(200)],
        |texto| {
            cliente.vetor_do_conteudo(Conteudo::Texto {
                titulo: None,
                texto: texto.clone(),
            })?;
            Ok(())
        },
    )?;
    println!("memória depois dos textos: {}", memoria(&biblioteca)?);

    if !imagens.is_empty() {
        medir_pedidos("vetor da imagem", 5, &imagens, |imagem| {
            cliente.vetor_do_conteudo(Conteudo::Imagem(imagem.clone()))?;
            Ok(())
        })?;
        println!("memória depois das imagens: {}", memoria(&biblioteca)?);
        medir_com_a_fila_cheia(&cliente, &imagens)?;
        println!("memória depois da fila: {}", memoria(&biblioteca)?);
    }

    medir_pedidos("conferir a soma do modelo", 1, &[()], |()| {
        Ok(cliente.conferir_modelo()?)
    })?;
    let fim = Instant::now();
    esperar_fechar(&biblioteca)?;
    println!(
        "fechou sozinho {:.1?} depois do último pedido",
        fim.elapsed()
    );
    Ok(())
}

fn encher(cliente: &Cliente, biblioteca: &Path) -> Resultado<()> {
    cliente.situacao()?;
    let mut banco = Connection::open(biblioteca.join("vetores.db"))?;
    let transacao = banco.transaction()?;
    let mut estado = 0x9E37_79B9_7F4A_7C15_u64;
    for item in 0..VETORES {
        let numeros: Vec<u8> = (0..NUMEROS)
            .map(|_| {
                estado ^= estado << 13;
                estado ^= estado >> 7;
                estado ^= estado << 17;
                (estado >> 56) as u8
            })
            .collect();
        transacao
            .prepare_cached(
                "INSERT INTO vetor (item, parte, receita, resumo, numeros)
                 VALUES (?1, 0, 3, zeroblob(32), ?2)",
            )?
            .execute(params![u128::from(item).to_be_bytes(), numeros])?;
    }
    transacao.commit()?;
    Ok(())
}

fn abrir_com_varios(cliente: &(impl Fn() -> Cliente + Sync)) -> Resultado<()> {
    let comeco = Instant::now();
    let respostas: Vec<_> = thread::scope(|linhas| {
        let linhas: Vec<_> = (0..CLIENTES)
            .map(|_| linhas.spawn(|| cliente().pesquisar("gatos", 50, Onde::EmTudo)))
            .collect();
        linhas
            .into_iter()
            .map(thread::ScopedJoinHandle::join)
            .collect()
    });
    for resposta in respostas {
        resposta.map_err(|_| "um cliente caiu")??;
    }
    println!(
        "{CLIENTES} clientes, do programa fechado à primeira resposta: {:.0?}",
        comeco.elapsed()
    );
    Ok(())
}

fn medir_com_a_fila_cheia(cliente: &Cliente, imagens: &[PathBuf]) -> Resultado<()> {
    let novos: Vec<_> = (VETORES..)
        .zip(imagens.iter().cycle())
        .take(60)
        .map(|(numero, imagem)| Novo {
            item: Identidade::from(u128::from(numero).to_be_bytes()),
            conteudo: Conteudo::Imagem(imagem.clone()),
        })
        .collect();
    let comeco = Instant::now();
    cliente.indexar(&novos)?;
    medir_pedidos("pesquisa com a fila cheia", 10, &FRASES, |frase| {
        cliente.pesquisar(frase, 50, Onde::EmTudo)?;
        Ok(())
    })?;
    while cliente.situacao()?.na_fila > 0 {
        thread::sleep(Duration::from_millis(20));
    }
    let cada = comeco.elapsed() / u32::try_from(novos.len())?;
    println!("indexar imagens: {cada:.0?} cada");
    Ok(())
}

fn medir_pedidos<T>(
    nome: &str,
    voltas: usize,
    entradas: &[T],
    pedido: impl Fn(&T) -> Resultado<()>,
) -> Resultado<()> {
    let mut tempos = Vec::new();
    for entrada in entradas.iter().cycle().take(voltas * entradas.len()) {
        thread::sleep(ENTRE_PEDIDOS);
        let comeco = Instant::now();
        pedido(entrada)?;
        tempos.push(comeco.elapsed());
    }
    tempos.sort_unstable();
    let quantil = |parte: usize| tempos[(tempos.len() * parte / 100).min(tempos.len() - 1)];
    println!(
        "{nome}: metade em {:.1?}, 95% em {:.1?}, pior {:.1?} ({} pedidos)",
        quantil(50),
        quantil(95),
        quantil(100),
        tempos.len()
    );
    Ok(())
}

fn programa() -> PathBuf {
    std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(|pasta| pasta.join("rookery-indexer"))
        .unwrap_or_default()
}

fn listar(pasta: PathBuf) -> Resultado<Vec<PathBuf>> {
    let mut imagens = Vec::new();
    for entrada in fs::read_dir(pasta.canonicalize()?)? {
        let caminho = entrada?.path();
        if caminho
            .extension()
            .is_some_and(|tipo| tipo == "png" || tipo == "jpg")
        {
            imagens.push(caminho);
        }
    }
    imagens.sort_unstable();
    Ok(imagens)
}

fn processos(biblioteca: &Path) -> Resultado<Vec<String>> {
    let saida = Command::new("pgrep").arg("-f").arg(biblioteca).output()?;
    Ok(String::from_utf8(saida.stdout)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn memoria(biblioteca: &Path) -> Resultado<String> {
    let processos = processos(biblioteca)?;
    let processo = processos.first().ok_or("o programa não está aberto")?;
    let saida = Command::new("footprint").args(["-p", processo]).output()?;
    let relato = String::from_utf8(saida.stdout)?;
    let medidas: Vec<_> = relato
        .lines()
        .map(str::trim)
        .filter(|linha| linha.starts_with("phys_footprint"))
        .collect();
    Ok(medidas.join(", "))
}

fn esperar_fechar(biblioteca: &Path) -> Resultado<()> {
    while !processos(biblioteca)?.is_empty() {
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}
