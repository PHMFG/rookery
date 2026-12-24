use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::config::DbConfig;
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::text_folding::{comparar_nomes, simplificar};
use crate::{Erro, Tipo};

pub(crate) const ESPERA: Duration = Duration::from_secs(20);
pub(crate) const ESPERA_DO_EXAME: Duration = Duration::from_secs(3);
const ESPERA_CURTA: Duration = Duration::from_millis(150);
const PAUSA: Duration = Duration::from_millis(5);
const MOTOR_DA_BUSCA: &str = "fts5";

const TABELA_DAS_MINIATURAS: &str = "CREATE TABLE IF NOT EXISTS miniaturas.miniatura (
     impressao BLOB PRIMARY KEY NOT NULL,
     dados BLOB NOT NULL
 ) STRICT";

pub(crate) const TABELA_DAS_ASSINATURAS: &str = "CREATE TABLE IF NOT EXISTS miniaturas.assinatura (
     impressao BLOB PRIMARY KEY NOT NULL REFERENCES miniatura (impressao) ON DELETE CASCADE,
     dados BLOB NOT NULL
 ) STRICT, WITHOUT ROWID";

pub(crate) type Uso = Arc<File>;

pub(crate) fn caminho_do_banco(pasta: &Path) -> PathBuf {
    pasta.join("rookery.db")
}

pub(crate) fn caminho_das_miniaturas(pasta: &Path) -> PathBuf {
    pasta.join("miniaturas.db")
}

pub(crate) fn abrir_para_gravar(pasta: &Path) -> Result<Connection, Erro> {
    let conexao = Connection::open(caminho_do_banco(pasta))?;
    configurar(&conexao, &caminho_das_miniaturas(pasta).to_string_lossy())?;
    Ok(conexao)
}

pub(crate) fn abrir_para_ler(pasta: &Path) -> Result<Connection, Erro> {
    let conexao = Connection::open_with_flags(
        caminho_do_banco(pasta),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let miniaturas = caminho_das_miniaturas(pasta);
    if miniaturas.is_file() {
        configurar(&conexao, &miniaturas.to_string_lossy())?;
    } else {
        configurar(&conexao, ":memory:")?;
        conexao.execute_batch(TABELA_DAS_MINIATURAS)?;
    }
    conexao.execute_batch(
        "PRAGMA main.cache_size = -512;
         PRAGMA miniaturas.cache_size = -256;
         PRAGMA query_only = ON;",
    )?;
    Ok(conexao)
}

pub(crate) fn abrir_para_vigiar(pasta: &Path) -> Result<Connection, Erro> {
    let conexao = Connection::open_with_flags(
        caminho_do_banco(pasta),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conexao.busy_timeout(ESPERA)?;
    conexao.execute_batch(
        "PRAGMA main.cache_size = -16;
         PRAGMA query_only = ON;",
    )?;
    Ok(conexao)
}

pub(crate) fn abrir_so_o_banco(pasta: &Path) -> Result<Connection, Erro> {
    let conexao = Connection::open_with_flags(
        caminho_do_banco(pasta),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conexao.busy_timeout(ESPERA)?;
    ensinar_funcoes(&conexao)?;
    Ok(conexao)
}

pub(crate) fn exigir_leitura(caminho: &Path) -> Result<(), Erro> {
    File::open(caminho)
        .map(drop)
        .map_err(Erro::arquivo(caminho))
}

pub(crate) fn cabecalho_das_miniaturas_danificado(pasta: &Path) -> Result<bool, Erro> {
    let caminho = caminho_das_miniaturas(pasta);
    if !caminho.exists() {
        return Ok(false);
    }
    exigir_leitura(&caminho)?;
    let lido = abrir_sem_tocar_no_diario(&caminho, ESPERA_CURTA).and_then(|conexao| {
        conexao.query_row("SELECT count(*) FROM sqlite_schema", [], |linha| {
            linha.get::<_, u32>(0)
        })
    });
    Ok(lido.is_err_and(|causa| esta_danificado(&causa)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Integridade {
    Inteiro,
    SoABusca,
    Danificado,
}

pub(crate) fn integridade(caminho: &Path, pergunta: &str) -> Result<Integridade, Erro> {
    match perguntar(caminho, pergunta) {
        Ok(respostas) if respostas == ["ok"] => Ok(Integridade::Inteiro),
        Ok(respostas)
            if respostas
                .iter()
                .all(|linha| linha.to_ascii_lowercase().contains(MOTOR_DA_BUSCA)) =>
        {
            Ok(Integridade::SoABusca)
        }
        Ok(_) => Ok(Integridade::Danificado),
        Err(causa) if esta_danificado(&causa) => Ok(Integridade::Danificado),
        Err(causa) if esta_ocupado(&causa) => Err(Erro::BibliotecaEmUso),
        Err(causa) => Err(causa.into()),
    }
}

pub(crate) fn abrir_sem_tocar_no_diario(
    caminho: &Path,
    espera: Duration,
) -> rusqlite::Result<Connection> {
    let conexao = Connection::open_with_flags(
        caminho,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conexao.busy_timeout(espera)?;
    conexao.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    Ok(conexao)
}

fn perguntar(caminho: &Path, pergunta: &str) -> rusqlite::Result<Vec<String>> {
    let conexao = abrir_sem_tocar_no_diario(caminho, ESPERA_DO_EXAME)?;
    let mut consulta = conexao.prepare(pergunta)?;
    consulta
        .query_map([], |linha| linha.get(0))?
        .collect::<Result<_, _>>()
}

pub(crate) fn esta_danificado(causa: &rusqlite::Error) -> bool {
    matches!(
        causa.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

pub(crate) fn dizer_se_esta_em_uso(erro: Erro) -> Erro {
    match erro {
        Erro::Banco(causa) if esta_ocupado(&causa) => Erro::BibliotecaEmUso,
        outro => outro,
    }
}

pub(crate) fn esta_ocupado(causa: &rusqlite::Error) -> bool {
    matches!(
        causa.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

pub(crate) fn preparar_miniaturas(conexao: &Connection) -> Result<(), Erro> {
    conexao.execute_batch(
        "PRAGMA main.journal_mode = WAL;
         PRAGMA miniaturas.journal_mode = WAL;",
    )?;
    conexao.execute_batch(TABELA_DAS_MINIATURAS)?;
    match conexao.execute_batch(TABELA_DAS_ASSINATURAS) {
        Err(causa) if !esta_danificado(&causa) => Err(causa.into()),
        _ => Ok(()),
    }
}

pub(crate) fn marcar_uso(pasta: &Path) -> Result<Uso, Erro> {
    let _minha_vez = travar_abertura(pasta)?;
    marcar_uso_na_vez(pasta)
}

pub(crate) fn marcar_uso_na_vez(pasta: &Path) -> Result<Uso, Erro> {
    let trava = travar(&caminho_do_uso(pasta), ESPERA, File::try_lock_shared)?;
    Ok(Arc::new(trava))
}

pub(crate) fn usar_sozinho(pasta: &Path) -> Result<File, Erro> {
    let _minha_vez = travar(&caminho_da_abertura(pasta), ESPERA_CURTA, File::try_lock)?;
    usar_sozinho_na_vez(pasta)
}

pub(crate) fn usar_sozinho_na_vez(pasta: &Path) -> Result<File, Erro> {
    travar(&caminho_do_uso(pasta), ESPERA_CURTA, File::try_lock)
}

pub(crate) fn travar_abertura(pasta: &Path) -> Result<File, Erro> {
    travar(&caminho_da_abertura(pasta), ESPERA, File::try_lock)
}

fn travar(
    caminho: &Path,
    espera: Duration,
    tentar: impl Fn(&File) -> Result<(), TryLockError>,
) -> Result<File, Erro> {
    let trava = File::create(caminho).map_err(Erro::arquivo(caminho))?;
    insistir(caminho, espera, || tentar(&trava))?;
    Ok(trava)
}

fn insistir(
    caminho: &Path,
    espera: Duration,
    tentar: impl Fn() -> Result<(), TryLockError>,
) -> Result<(), Erro> {
    let fim = Instant::now() + espera;
    loop {
        match tentar() {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(causa)) => return Err(Erro::arquivo(caminho)(causa)),
            Err(TryLockError::WouldBlock) if Instant::now() >= fim => {
                return Err(Erro::BibliotecaEmUso);
            }
            Err(TryLockError::WouldBlock) => thread::sleep(PAUSA),
        }
    }
}

pub(crate) fn agora() -> i64 {
    em_milissegundos(SystemTime::now())
}

pub(crate) fn em_milissegundos(quando: SystemTime) -> i64 {
    quando
        .duration_since(UNIX_EPOCH)
        .map_or(0, |desde| desde.as_millis() as i64)
}

pub(crate) fn ensinar_funcoes(conexao: &Connection) -> Result<(), Erro> {
    let puras = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conexao.create_scalar_function("simplificar", 1, puras, |argumentos| {
        Ok(simplificar(&argumentos.get::<String>(0)?))
    })?;
    conexao.create_scalar_function("tipo_da_extensao", 1, puras, |argumentos| {
        Ok(Tipo::da_extensao(&argumentos.get::<String>(0)?).codigo())
    })?;
    conexao.create_collation("alfabetica", comparar_nomes)?;
    Ok(())
}

fn configurar(conexao: &Connection, miniaturas: &str) -> Result<(), Erro> {
    conexao.busy_timeout(ESPERA)?;
    ensinar_funcoes(conexao)?;
    conexao.execute("ATTACH DATABASE ?1 AS miniaturas", [miniaturas])?;
    conexao.execute_batch(
        "PRAGMA main.synchronous = NORMAL;
         PRAGMA miniaturas.synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA main.cache_size = -2048;
         PRAGMA miniaturas.cache_size = -1024;
         PRAGMA mmap_size = 0;",
    )?;
    Ok(())
}

pub(crate) fn caminho_do_uso(pasta: &Path) -> PathBuf {
    pasta.join("uso.lock")
}

fn caminho_da_abertura(pasta: &Path) -> PathBuf {
    pasta.join("abertura.lock")
}
