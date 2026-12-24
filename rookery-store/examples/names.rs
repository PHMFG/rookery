use std::error::Error;
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use rookery_store::{Consulta, Entrada, Erro, Leitor, Ordenacao};

const RODADAS: usize = 9;

fn main() -> Result<(), Box<dyn Error>> {
    let pasta = std::env::args()
        .nth(1)
        .ok_or("diga a pasta da biblioteca")?;
    match std::env::args().nth(2).as_deref() {
        Some("lote") => medir_memoria(&pasta, |leitor, entradas| {
            Ok(leitor.nomes(entradas.iter().map(|entrada| entrada.ordem))?)
        }),
        Some("fichas") => medir_memoria(&pasta, |leitor, entradas| {
            entradas
                .iter()
                .map(|entrada| Ok(leitor.ficha(leitor.identificador(entrada.ordem)?)?))
                .collect::<Result<Vec<_>, Box<dyn Error>>>()
        }),
        _ => Ok(medir_tempo(&pasta)?),
    }
}

fn medir_tempo(pasta: &str) -> Result<(), Erro> {
    let leitor = Leitor::abrir(pasta)?;
    for ordenacao in [Ordenacao::MaisNovos, Ordenacao::Nome] {
        let consulta = Consulta {
            ordenacao,
            ..Consulta::default()
        };
        let entradas = leitor.procurar(&consulta)?;
        println!("{} itens, {ordenacao:?}", entradas.len());
        escrever("procurar", || leitor.procurar(&consulta))?;
        escrever("nomes", || {
            leitor.nomes(entradas.iter().map(|entrada| entrada.ordem))
        })?;
        escrever("procurar_com_nomes", || {
            leitor.procurar_com_nomes(&consulta)
        })?;
    }
    Ok(())
}

fn escrever<T>(nome: &str, fazer: impl Fn() -> Result<T, Erro>) -> Result<(), Erro> {
    let mut tempos = Vec::with_capacity(RODADAS);
    for _ in 0..RODADAS {
        let inicio = Instant::now();
        black_box(fazer()?);
        tempos.push(inicio.elapsed());
    }
    tempos.sort();
    let em_ms = |tempo: Duration| tempo.as_secs_f64() * 1000.0;
    println!(
        "{:>8.1} ms no meio, {:.1} ms o melhor: {nome}",
        em_ms(tempos[RODADAS / 2]),
        em_ms(tempos[0])
    );
    Ok(())
}

fn medir_memoria<T>(
    pasta: &str,
    ler: impl Fn(&Leitor, &[Entrada]) -> Result<T, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let leitor = Leitor::abrir(pasta)?;
    let entradas = leitor.procurar(&Consulta::default())?;
    let antes = memoria()?;
    let inicio = Instant::now();
    let lidos = black_box(ler(&leitor, &entradas)?);
    let tempo = inicio.elapsed();
    let depois = memoria()?;
    black_box(&lidos);
    println!(
        "{} itens em {tempo:?}, de {antes} a {depois}",
        entradas.len()
    );
    Ok(())
}

fn memoria() -> Result<String, Box<dyn Error>> {
    let eu = std::process::id().to_string();
    let resposta = Command::new("/usr/bin/footprint").arg(&eu).output()?;
    let texto = String::from_utf8(resposta.stdout)?;
    let linha = texto
        .lines()
        .find_map(|linha| linha.trim().strip_prefix("phys_footprint: "));
    Ok(linha.ok_or("o footprint não respondeu")?.to_owned())
}
