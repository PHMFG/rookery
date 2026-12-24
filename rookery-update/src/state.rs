use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

use crate::Erro;

const INTERVALO: Duration = Duration::from_secs(23 * 60 * 60);

#[derive(Clone, Debug)]
pub(crate) struct Estado {
    pasta: PathBuf,
}

#[derive(Debug)]
pub(crate) struct Trava(File);

impl Drop for Trava {
    fn drop(&mut self) {
        self.0.unlock().ok();
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Registro {
    procurado_em: Option<u64>,
    adiado_no_dia: Option<String>,
}

impl Estado {
    pub const fn novo(pasta: PathBuf) -> Self {
        Self { pasta }
    }

    pub fn esta_na_hora(&self, agora: SystemTime) -> bool {
        self.registro()
            .procurado_em
            .and_then(|segundos| segundos_desde_1970(agora).checked_sub(segundos))
            .is_none_or(|passados| passados >= INTERVALO.as_secs())
    }

    pub fn adiado(&self, agora: SystemTime) -> bool {
        let hoje = dia(agora, &TimeZone::system());
        hoje.is_some() && self.registro().adiado_no_dia == hoje
    }

    pub fn anotar_procura(&self, agora: SystemTime) -> Result<(), Erro> {
        self.gravar_registro(&Registro {
            procurado_em: Some(segundos_desde_1970(agora)),
            ..self.registro()
        })
    }

    pub fn adiar(&self, agora: SystemTime) -> Result<(), Erro> {
        self.gravar_registro(&Registro {
            adiado_no_dia: dia(agora, &TimeZone::system()),
            ..self.registro()
        })
    }

    pub fn guardar_texto(&self, texto: &str) -> Result<(), Erro> {
        self.gravar(&self.texto(), texto.as_bytes())
    }

    pub fn receber_texto(&self) -> Result<Option<String>, Erro> {
        let caminho = self.texto();
        let dados = match fs::read(&caminho) {
            Err(causa) if causa.kind() == ErrorKind::NotFound => return Ok(None),
            dados => dados.map_err(Erro::arquivo(&caminho))?,
        };
        fs::remove_file(&caminho).map_err(Erro::arquivo(&caminho))?;
        Ok(String::from_utf8(dados)
            .ok()
            .filter(|texto| !texto.is_empty()))
    }

    pub fn travar(&self) -> Result<Option<Trava>, Erro> {
        self.criar_pasta()?;
        let caminho = self.pasta.join("atualizacao.lock");
        let trava = File::create(&caminho).map_err(Erro::arquivo(&caminho))?;
        match trava.try_lock() {
            Ok(()) => Ok(Some(Trava(trava))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(causa)) => Err(Erro::Arquivo { caminho, causa }),
        }
    }

    fn registro(&self) -> Registro {
        fs::read(self.caminho_do_registro())
            .ok()
            .and_then(|dados| serde_json::from_slice(&dados).ok())
            .unwrap_or_default()
    }

    fn gravar_registro(&self, registro: &Registro) -> Result<(), Erro> {
        let caminho = self.caminho_do_registro();
        let dados =
            serde_json::to_vec(registro).map_err(|causa| Erro::arquivo(&caminho)(causa.into()))?;
        self.gravar(&caminho, &dados)
    }

    fn gravar(&self, caminho: &Path, dados: &[u8]) -> Result<(), Erro> {
        self.criar_pasta()?;
        let provisorio = caminho.with_extension("novo");
        fs::write(&provisorio, dados).map_err(Erro::arquivo(&provisorio))?;
        fs::rename(&provisorio, caminho).map_err(Erro::arquivo(caminho))
    }

    fn criar_pasta(&self) -> Result<(), Erro> {
        fs::create_dir_all(&self.pasta).map_err(Erro::arquivo(&self.pasta))
    }

    fn caminho_do_registro(&self) -> PathBuf {
        self.pasta.join("atualizacao.json")
    }

    fn texto(&self) -> PathBuf {
        self.pasta.join("reabrir.txt")
    }
}

fn segundos_desde_1970(agora: SystemTime) -> u64 {
    agora
        .duration_since(UNIX_EPOCH)
        .map_or(0, |desde| desde.as_secs())
}

fn dia(agora: SystemTime, fuso: &TimeZone) -> Option<String> {
    let instante = Timestamp::try_from(agora).ok()?;
    Some(instante.to_zoned(fuso.clone()).date().to_string())
}

#[cfg(test)]
mod testes {
    use std::time::{Duration, SystemTime};

    use jiff::civil::date;
    use jiff::tz::{TimeZone, offset};

    use super::{Estado, dia};

    #[test]
    fn trava_solta_mesmo_se_um_programa_filho_ainda_tem_uma_copia() {
        let pasta = tempfile::tempdir().unwrap();
        let estado = Estado::novo(pasta.path().to_owned());
        let trava = estado.travar().unwrap().unwrap();
        let copia_do_filho = trava.0.try_clone().unwrap();
        assert!(estado.travar().unwrap().is_none());
        drop(trava);
        assert!(estado.travar().unwrap().is_some());
        drop(copia_do_filho);
    }

    #[test]
    fn o_dia_vira_a_meia_noite_de_quem_usa() {
        let tres_horas_a_menos = TimeZone::fixed(offset(-3));
        let fim_do_dia: SystemTime = date(2026, 12, 22)
            .at(23, 59, 59, 0)
            .to_zoned(tres_horas_a_menos.clone())
            .unwrap()
            .timestamp()
            .into();
        let um_segundo_depois = fim_do_dia + Duration::from_secs(1);
        assert_eq!(
            dia(fim_do_dia, &tres_horas_a_menos).as_deref(),
            Some("2026-12-22")
        );
        assert_eq!(
            dia(um_segundo_depois, &tres_horas_a_menos).as_deref(),
            Some("2026-12-23")
        );
    }
}
