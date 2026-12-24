use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use blake3::Hasher;
use zip::ZipWriter;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;

use crate::identity::{Identidade, Selo};
use crate::manifest::{Anuncio, MAIOR_PACOTE};
use crate::workshop::apagar;
use crate::{Erro, archive};

pub fn empacotar(app: &Path, pacote: &Path) -> Result<(), Erro> {
    let nome = nome_em_texto(app)?;
    let saida = File::create_new(pacote).map_err(Erro::arquivo(pacote))?;
    let mut zip = ZipWriter::new(saida);
    acrescentar(&mut zip, app, &nome)?;
    zip.finish()
        .map_err(ZipError::into)
        .and_then(|saida| saida.sync_all())
        .map_err(Erro::arquivo(pacote))
}

fn acrescentar(zip: &mut ZipWriter<File>, origem: &Path, nome: &str) -> Result<(), Erro> {
    let dados = fs::symlink_metadata(origem).map_err(Erro::arquivo(origem))?;
    let ajustes = SimpleFileOptions::default()
        .unix_permissions(permissoes_que_deixam_apagar(dados.permissions().mode()))
        .large_file(dados.len() > u64::from(u32::MAX));
    if dados.is_symlink() {
        let alvo = fs::read_link(origem).map_err(Erro::arquivo(origem))?;
        zip.add_symlink_from_path(nome, alvo, ajustes)
            .map_err(ZipError::into)
            .map_err(Erro::arquivo(origem))
    } else if dados.is_dir() {
        zip.add_directory(nome, ajustes)
            .map_err(ZipError::into)
            .map_err(Erro::arquivo(origem))?;
        acrescentar_conteudo(zip, origem, nome)
    } else {
        zip.start_file(nome, ajustes)
            .map_err(ZipError::into)
            .and_then(|()| io::copy(&mut File::open(origem)?, zip))
            .map(drop)
            .map_err(Erro::arquivo(origem))
    }
}

const fn permissoes_que_deixam_apagar(modo: u32) -> u32 {
    const DONO_ESCREVE: u32 = 0o200;
    const SEM_ESCRITA_DOS_OUTROS: u32 = 0o755;
    (modo | DONO_ESCREVE) & SEM_ESCRITA_DOS_OUTROS
}

fn acrescentar_conteudo(zip: &mut ZipWriter<File>, pasta: &Path, nome: &str) -> Result<(), Erro> {
    let mut entradas = fs::read_dir(pasta)
        .and_then(|entradas| {
            entradas
                .map(|entrada| entrada.map(|entrada| entrada.path()))
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(Erro::arquivo(pasta))?;
    entradas.sort();
    for entrada in entradas {
        let nome = format!("{nome}/{}", nome_em_texto(&entrada)?);
        acrescentar(zip, &entrada, &nome)?;
    }
    Ok(())
}

pub fn descrever(pacote: &Path, novidades: &str) -> Result<String, Erro> {
    let arquivo = nome_que_o_github_nao_muda(pacote)?;
    let identidade = identidade_do_pacote(pacote)?;
    let mut calculo = Hasher::new();
    let tamanho = File::open(pacote)
        .and_then(|leitura| calculo.update_reader(leitura).map(|lido| lido.count()))
        .map_err(Erro::arquivo(pacote))?;
    if tamanho > MAIOR_PACOTE {
        return Err(Erro::RespostaGrande {
            limite: MAIOR_PACOTE,
        });
    }
    serde_json::to_string_pretty(&Anuncio {
        identificador: identidade.identificador,
        versao: identidade.versao,
        arquivo,
        tamanho,
        impressao: calculo.finalize().to_string(),
        novidades: novidades.trim().to_owned(),
    })
    .map_err(|causa| Erro::AnuncioIlegivel(causa.to_string()))
}

fn identidade_do_pacote(pacote: &Path) -> Result<Identidade, Erro> {
    let conferencia = pacote.with_extension("conferencia");
    apagar(&conferencia)?;
    fs::create_dir(&conferencia).map_err(Erro::arquivo(&conferencia))?;
    let identidade = archive::extrair(pacote, &conferencia).and_then(|app| {
        Selo::do_app(&app)?.exigir(&app)?;
        Identidade::do_app(&app)
    });
    apagar(&conferencia)?;
    identidade
}

fn nome_que_o_github_nao_muda(pacote: &Path) -> Result<String, Erro> {
    let nome = nome_em_texto(pacote)?;
    if nome
        .chars()
        .all(|letra| letra.is_ascii_alphanumeric() || matches!(letra, '-' | '_' | '.'))
    {
        Ok(nome)
    } else {
        Err(Erro::PacoteInvalido(format!(
            "o nome {nome} só pode ter letras sem acento, números, ponto e hífen"
        )))
    }
}

fn nome_em_texto(caminho: &Path) -> Result<String, Erro> {
    caminho
        .file_name()
        .and_then(|nome| nome.to_str())
        .map(str::to_owned)
        .ok_or_else(|| Erro::PacoteInvalido(format!("nome ilegível em {}", caminho.display())))
}
