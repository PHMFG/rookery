use std::error::Error;
use std::hint::black_box;
use std::process::Command;
use std::time::Instant;

use rookery_store::{Autor, Biblioteca, Repeticao};

fn main() -> Result<(), Box<dyn Error>> {
    let pasta = std::env::args()
        .nth(1)
        .ok_or("diga a pasta da biblioteca")?;
    let mut biblioteca = Biblioteca::abrir(&pasta, Autor::terminal("repetidos"))?;
    let inicio = Instant::now();
    let feitas = biblioteca.preparar_repetidos(&|_, _| {})?;
    println!("{feitas} assinaturas em {:?}", inicio.elapsed());
    let leitor = biblioteca.leitor()?;
    println!("{} itens, {}", leitor.quantos()?, memoria()?);
    for _ in 0..3 {
        let inicio = Instant::now();
        let grupos = black_box(leitor.repetidos()?);
        let tempo = inicio.elapsed();
        let parecidos = grupos
            .iter()
            .filter(|grupo| grupo.repeticao == Repeticao::Parecidos)
            .count();
        println!(
            "{parecidos} grupos de parecidos e {} de iguais em {tempo:?}, {}",
            grupos.len() - parecidos,
            memoria()?
        );
    }
    Ok(())
}

fn memoria() -> Result<String, Box<dyn Error>> {
    let eu = std::process::id().to_string();
    let resposta = Command::new("/usr/bin/footprint").arg(&eu).output()?;
    let texto = String::from_utf8(resposta.stdout)?;
    let linhas: Vec<&str> = texto
        .lines()
        .map(str::trim)
        .filter(|linha| linha.starts_with("phys_footprint"))
        .collect();
    Ok(linhas.join(", "))
}
