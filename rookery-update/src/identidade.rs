use std::path::Path;
use std::process::{Command, Output};

use semver::Version;

use crate::Erro;

const PLUTIL: &str = "/usr/bin/plutil";
const CODESIGN: &str = "/usr/bin/codesign";
const REQUISITO_NAO_ATENDIDO: i32 = 3;

#[derive(Clone, Debug)]
pub(crate) struct Identidade {
    pub identificador: String,
    pub versao: Version,
}

impl Identidade {
    pub fn do_app(app: &Path) -> Result<Self, Erro> {
        let versao = ler_do_app(app, "CFBundleShortVersionString")?;
        Ok(Self {
            identificador: identificador(app)?,
            versao: Version::parse(&versao).map_err(|_| Erro::VersaoInvalida(versao))?,
        })
    }

    pub fn exigir_igual(&self, recebida: &Self) -> Result<(), Erro> {
        exigir_mesmo_app(&self.identificador, &recebida.identificador)?;
        if self.versao == recebida.versao {
            Ok(())
        } else {
            Err(Erro::VersaoDiferente {
                esperada: self.versao.clone(),
                recebida: recebida.versao.clone(),
            })
        }
    }
}

pub(crate) fn exigir_mesmo_app(esperado: &str, recebido: &str) -> Result<(), Erro> {
    if esperado == recebido {
        Ok(())
    } else {
        Err(Erro::OutroApp {
            esperado: esperado.to_owned(),
            recebido: recebido.to_owned(),
        })
    }
}

pub(crate) fn identificador(app: &Path) -> Result<String, Erro> {
    ler_do_app(app, "CFBundleIdentifier")
}

fn ler_do_app(app: &Path, campo: &str) -> Result<String, Erro> {
    let saida = rodar(
        Command::new(PLUTIL)
            .args(["-extract", campo, "raw", "-o", "-"])
            .arg(app.join("Contents/Info.plist")),
        "plutil",
    )?;
    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).trim().to_owned())
    } else {
        Err(Erro::PacoteInvalido(format!(
            "o Info.plist não tem {campo}"
        )))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Selo {
    Nenhum,
    Local,
    Equipe(String),
}

impl Selo {
    pub fn do_app(app: &Path) -> Result<Self, Erro> {
        let saida = rodar(
            Command::new(CODESIGN)
                .args(["--display", "--verbose=2"])
                .arg(app),
            "codesign",
        )?;
        let texto = String::from_utf8_lossy(&saida.stderr);
        if saida.status.success() {
            Ok(Self::ler(&texto))
        } else if texto.contains("not signed at all") {
            Ok(Self::Nenhum)
        } else {
            Err(Erro::Programa {
                nome: "codesign",
                causa: texto.trim().to_owned(),
            })
        }
    }

    fn ler(texto: &str) -> Self {
        let equipe = texto
            .lines()
            .find_map(|linha| linha.strip_prefix("TeamIdentifier="))
            .filter(|equipe| equipe.chars().all(|letra| letra.is_ascii_alphanumeric()));
        match equipe {
            Some(equipe) => Self::Equipe(equipe.to_owned()),
            None if texto.contains("linker-signed") => Self::Nenhum,
            None => Self::Local,
        }
    }

    pub fn exigir(&self, novo: &Path) -> Result<(), Erro> {
        let requisito = match self {
            Self::Nenhum => return Ok(()),
            Self::Local => None,
            Self::Equipe(equipe) => Some(format!(
                "-R=anchor apple generic and certificate leaf[subject.OU] = \"{equipe}\""
            )),
        };
        let saida = rodar(
            Command::new(CODESIGN)
                .args(["--verify", "--deep", "--strict"])
                .args(requisito)
                .arg(novo),
            "codesign",
        )?;
        match (saida.status.code(), self) {
            (Some(0), _) => Ok(()),
            (Some(REQUISITO_NAO_ATENDIDO), Self::Equipe(equipe)) => {
                Err(Erro::OutroDesenvolvedor(equipe.clone()))
            }
            _ => {
                let causa = String::from_utf8_lossy(&saida.stderr);
                Err(Erro::SeloQuebrado(causa.trim().to_owned()))
            }
        }
    }
}

fn rodar(comando: &mut Command, nome: &'static str) -> Result<Output, Erro> {
    comando.output().map_err(|causa| Erro::Programa {
        nome,
        causa: causa.to_string(),
    })
}

#[cfg(test)]
mod testes {
    use std::process::Command;

    use super::{CODESIGN, Selo};
    use crate::Erro;

    #[test]
    fn app_de_outra_equipe_e_recusado() {
        let pasta = tempfile::tempdir().unwrap();
        let programa = pasta.path().join("programa");
        std::fs::copy("/usr/bin/true", &programa).unwrap();
        let assinado = Command::new(CODESIGN)
            .args(["--force", "--sign", "-"])
            .arg(&programa)
            .output()
            .unwrap();
        assert!(assinado.status.success());
        assert!(Selo::Local.exigir(&programa).is_ok());
        let erro = Selo::Equipe("ABCDE12345".to_owned())
            .exigir(&programa)
            .unwrap_err();
        assert!(matches!(erro, Erro::OutroDesenvolvedor(equipe) if equipe == "ABCDE12345"));
    }

    #[test]
    fn equipe_sai_da_descricao_do_codesign() {
        let texto = "Identifier=com.exemplo.app\nAuthority=Apple Root CA\nTeamIdentifier=ABCDE12345\nSealed Resources version=2";
        assert_eq!(Selo::ler(texto), Selo::Equipe("ABCDE12345".to_owned()));
    }

    #[test]
    fn assinatura_feita_no_proprio_mac_nao_tem_equipe() {
        let texto = "flags=0x2(adhoc)\nSignature=adhoc\nTeamIdentifier=not set";
        assert_eq!(Selo::ler(texto), Selo::Local);
    }

    #[test]
    fn selo_posto_pelo_montador_nao_protege_o_pacote() {
        let texto = "flags=0x20002(adhoc,linker-signed)\nTeamIdentifier=not set";
        assert_eq!(Selo::ler(texto), Selo::Nenhum);
    }

    #[test]
    fn equipe_nao_leva_texto_para_dentro_do_requisito() {
        let texto = "TeamIdentifier=A\" or anchor apple or \"";
        assert_eq!(Selo::ler(texto), Selo::Local);
    }
}
