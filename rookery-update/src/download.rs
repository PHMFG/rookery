use std::fs::File;
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::path::Path;

use blake3::Hasher;

use crate::network::Rede;
use crate::{Erro, Novidade};

const BLOCO: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Andamento {
    Baixando { recebidos: u64, total: u64 },
    Extraindo,
    Conferindo,
    Gravando,
}

pub(crate) fn avisar(
    acompanhar: &mut impl FnMut(Andamento) -> ControlFlow<()>,
    andamento: Andamento,
) -> Result<(), Erro> {
    match acompanhar(andamento) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Erro::Cancelada),
    }
}

pub(crate) fn baixar(
    rede: &Rede,
    novidade: &Novidade,
    destino: &Path,
    acompanhar: &mut impl FnMut(Andamento) -> ControlFlow<()>,
) -> Result<(), Erro> {
    let esperados = novidade.tamanho;
    let mut recebidos = 0;
    let mut progresso = |recebidos| {
        let total = esperados;
        avisar(acompanhar, Andamento::Baixando { recebidos, total })
    };
    progresso(recebidos)?;
    let mut entrada = rede.baixar(&novidade.url)?;
    let mut saida = File::create_new(destino).map_err(Erro::arquivo(destino))?;
    let mut calculo = Hasher::new();
    let mut bloco = vec![0; BLOCO];
    loop {
        let lidos = match entrada.read(&mut bloco) {
            Ok(0) => break,
            Ok(lidos) => lidos,
            Err(_) => {
                return Err(Erro::DownloadCortado {
                    recebidos,
                    esperados,
                });
            }
        };
        recebidos += lidos as u64;
        if recebidos > esperados {
            return Err(Erro::RespostaGrande { limite: esperados });
        }
        calculo.update(&bloco[..lidos]);
        saida
            .write_all(&bloco[..lidos])
            .map_err(Erro::arquivo(destino))?;
        progresso(recebidos)?;
    }
    if recebidos < esperados {
        Err(Erro::DownloadCortado {
            recebidos,
            esperados,
        })
    } else if calculo.finalize() == novidade.impressao {
        Ok(())
    } else {
        Err(Erro::PacoteAdulterado)
    }
}
