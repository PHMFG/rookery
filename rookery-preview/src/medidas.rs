use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const CAIXAS_COM_TRILHA: [&[u8; 4]; 2] = [b"moov", b"trak"];
const CAIXA_DA_TRILHA: &[u8; 4] = b"tkhd";
const CABECALHO_DA_CAIXA: u64 = 8;
const TAMANHO_COMPRIDO: u64 = 8;
const MAIOR_TRILHA: u64 = 256;

pub(crate) fn da_imagem(caminho: &Path) -> Option<(u32, u32)> {
    let medida = imagesize::size(caminho).ok()?;
    Some((
        lado(u32::try_from(medida.width).ok()?),
        lado(u32::try_from(medida.height).ok()?),
    ))
}

const fn lado(medida: u32) -> u32 {
    medida.cast_signed().unsigned_abs()
}

pub(crate) fn do_video(caminho: &Path) -> Option<(u32, u32)> {
    let mut arquivo = File::open(caminho).ok()?;
    let fim = arquivo.metadata().ok()?.len();
    procurar_trilha(&mut arquivo, 0, fim)
}

fn procurar_trilha(arquivo: &mut File, mut aqui: u64, fim: u64) -> Option<(u32, u32)> {
    while aqui.checked_add(CABECALHO_DA_CAIXA)? <= fim {
        arquivo.seek(SeekFrom::Start(aqui)).ok()?;
        let mut cabecalho = [0; 8];
        arquivo.read_exact(&mut cabecalho).ok()?;
        let [a, b, c, d, nome @ ..] = cabecalho;
        let mut comeco = aqui + CABECALHO_DA_CAIXA;
        let depois = match u32::from_be_bytes([a, b, c, d]) {
            0 => fim,
            1 => {
                let mut comprido = [0; 8];
                arquivo.read_exact(&mut comprido).ok()?;
                comeco += TAMANHO_COMPRIDO;
                aqui.checked_add(u64::from_be_bytes(comprido))?
            }
            tamanho => aqui + u64::from(tamanho),
        };
        if depois <= aqui || depois > fim {
            return None;
        }
        if &nome == CAIXA_DA_TRILHA {
            return ler_trilha(arquivo, comeco, depois);
        }
        if CAIXAS_COM_TRILHA.contains(&&nome)
            && let Some(medida) = procurar_trilha(arquivo, comeco, depois)
        {
            return Some(medida);
        }
        aqui = depois;
    }
    None
}

fn ler_trilha(arquivo: &mut File, comeco: u64, fim: u64) -> Option<(u32, u32)> {
    let tamanho = fim
        .checked_sub(comeco)
        .filter(|bytes| *bytes <= MAIOR_TRILHA)?;
    let mut trilha = vec![0; usize::try_from(tamanho).ok()?];
    arquivo.seek(SeekFrom::Start(comeco)).ok()?;
    arquivo.read_exact(&mut trilha).ok()?;
    let [a, b, _, _, c, d, _, _] = *trilha.last_chunk::<8>()?;
    let medida = (
        u32::from(u16::from_be_bytes([a, b])),
        u32::from(u16::from_be_bytes([c, d])),
    );
    (medida.0 > 0 && medida.1 > 0).then_some(medida)
}
