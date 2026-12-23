use std::time::{Duration, Instant};

use rookery_store::{
    Autor, Avaliacao, Biblioteca, Consulta, Erro, Ordenacao, Quais, Regra, Rigor, Tipo, examinar,
};

const RODADAS: u32 = 15;

fn main() -> Result<(), Erro> {
    let pasta = std::env::args().nth(1).unwrap_or_default();
    let inicio = Instant::now();
    let mut biblioteca = Biblioteca::abrir(&pasta, Autor::terminal("tempos"))?;
    escrever("abrir", inicio.elapsed());
    let leitor = biblioteca.leitor()?;
    println!("{} itens", leitor.quantos()?);
    let itens = leitor.identificadores(&Consulta::default())?;
    let preparar = Instant::now();
    if leitor.etiquetas()?.is_empty() {
        let feitas = biblioteca.refazer_miniaturas(Quais::Todas, &|_, _| {})?;
        escrever(&format!("refazer {feitas} miniaturas"), preparar.elapsed());
        for (numero, parte) in itens.chunks(itens.len() / 20 + 1).enumerate() {
            let inicio = Instant::now();
            biblioteca.etiquetar(parte, &[&format!("etiqueta {numero}"), "todas"])?;
            escrever(
                &format!("etiquetar {} itens", parte.len()),
                inicio.elapsed(),
            );
        }
    }
    let nota = Avaliacao::nova(4).unwrap_or(Avaliacao::MAIOR);
    biblioteca.avaliar(&itens[..itens.len() / 10], nota)?;
    let desfazer = Instant::now();
    biblioteca.desfazer()?;
    escrever("desfazer 10 mil avaliações", desfazer.elapsed());
    biblioteca.refazer()?;
    let leitor = biblioteca.leitor()?;
    let casos = [
        ("tudo", vec![]),
        ("texto: 04", vec![Regra::Texto("04".into())]),
        ("texto: 042", vec![Regra::Texto("042".into())]),
        ("texto: etiqueta", vec![Regra::Texto("etiqueta".into())]),
        ("texto: jpg 12", vec![Regra::Texto("jpg 12".into())]),
        ("etiqueta", vec![Regra::Etiqueta("etiqueta 3".into())]),
        ("cor", vec![Regra::PertoDaCor([30, 60, 220])]),
        (
            "tipo, cor, avaliação e texto",
            vec![
                Regra::Tipo(Tipo::Imagem),
                Regra::PertoDaCor([30, 60, 220]),
                Regra::AvaliacaoMinima(Avaliacao::MAIOR),
                Regra::Texto("jpg".into()),
            ],
        ),
    ];
    for (nome, regras) in casos {
        for ordenacao in [Ordenacao::MaisNovos, Ordenacao::Nome] {
            let consulta = Consulta {
                regras: regras.clone(),
                ordenacao,
                ..Consulta::default()
            };
            let mut tempos = Vec::new();
            let mut achados = 0;
            for _ in 0..RODADAS {
                let inicio = Instant::now();
                achados = leitor.procurar(&consulta)?.len();
                tempos.push(inicio.elapsed());
            }
            tempos.sort();
            escrever(
                &format!("{nome} ({ordenacao:?}, {achados})"),
                tempos[tempos.len() / 2],
            );
        }
    }
    drop((leitor, biblioteca));
    for rigor in [Rigor::Rapido, Rigor::Completo] {
        let inicio = Instant::now();
        let exame = examinar(pasta.as_ref(), rigor, &|_, _| {})?;
        escrever(
            &format!("conferir {rigor:?}, {} problemas", exame.problemas.len()),
            inicio.elapsed(),
        );
    }
    Ok(())
}

fn escrever(nome: &str, tempo: Duration) {
    println!("{:>9.1} ms  {nome}", tempo.as_secs_f64() * 1000.0);
}
