use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use rookery_store::{Autor, Avaliacao, Biblioteca, Consulta, Ponto, Regra, Tipo};

const CORES: [(&str, [u8; 3]); 4] = [
    ("gralha.png", [40, 60, 90]),
    ("araucaria.png", [60, 110, 60]),
    ("tuiuiu.png", [200, 60, 50]),
    ("ninho.png", [180, 140, 90]),
];

fn main() -> Result<(), Box<dyn Error>> {
    let destino = std::env::args().nth(1).ok_or("diga a pasta de destino")?;
    let destino = Path::new(&destino);
    if destino.exists() {
        return Err("a pasta de destino já existe".into());
    }
    let oficina = destino.with_extension("oficina");
    fs::create_dir(&oficina)?;
    let montagem = montar(destino, &oficina);
    fs::remove_dir_all(&oficina)?;
    montagem
}

fn montar(destino: &Path, oficina: &Path) -> Result<(), Box<dyn Error>> {
    let mut biblioteca = Biblioteca::abrir_ou_criar(destino, Autor::tela("exemplar"))?;
    let mut itens = Vec::new();
    for (nome, cor) in CORES {
        itens.push(biblioteca.guardar(&foto(oficina, nome, cor)?)?.item());
    }
    let nota = escrever(oficina, "nota.txt", "A gralha guarda o pinhão.")?;
    itens.push(biblioteca.guardar(&nota)?.item());
    let nova = escrever(
        oficina,
        "nota.txt",
        "A gralha guarda o pinhão e esquece onde.",
    )?;
    let nova = Biblioteca::preparar(destino, &nova)?;
    biblioteca.trocar_conteudo(itens[4], &nova)?;

    let aves = biblioteca.criar_pasta("Aves", None)?;
    let azuis = biblioteca.criar_pasta("Azuis", Some(aves))?;
    biblioteca.por_na_pasta(&itens[..1], azuis)?;
    biblioteca.por_na_pasta(&itens[2..3], aves)?;
    biblioteca.etiquetar(&itens[..3], &["Paraná"])?;
    biblioteca.etiquetar(&itens[..1], &["azul"])?;
    biblioteca.avaliar(&itens[..2], Avaliacao::MAIOR)?;
    biblioteca.anotar(itens[0], "Vista no alto da araucária")?;
    biblioteca.dizer_de_onde_veio(itens[0], "https://exemplo.com/gralha")?;
    let consulta = Consulta::default()
        .com(Regra::Tipo(Tipo::Imagem))
        .com(Regra::Etiqueta("Paraná".into()));
    biblioteca.salvar_consulta("Imagens do Paraná", &consulta)?;
    biblioteca.guardar_dado("largura", b"320")?;
    biblioteca.mandar_para_lixeira(&itens[3..4])?;
    biblioteca.renomear(itens[1], "pinheiro.png")?;
    let ponto = Ponto::novo(0.5, 0.25).ok_or("o ponto está dentro da imagem")?;
    biblioteca.criar_anotacao(itens[0], ponto, "O bico é azul")?;
    Ok(())
}

fn foto(oficina: &Path, nome: &str, cor: [u8; 3]) -> Result<PathBuf, Box<dyn Error>> {
    let caminho = oficina.join(nome);
    RgbImage::from_pixel(96, 64, Rgb(cor)).save(&caminho)?;
    Ok(caminho)
}

fn escrever(oficina: &Path, nome: &str, conteudo: &str) -> Result<PathBuf, Box<dyn Error>> {
    let caminho = oficina.join(nome);
    fs::write(&caminho, conteudo)?;
    Ok(caminho)
}
