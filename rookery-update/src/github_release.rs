use semver::Version;
use serde::Deserialize;

use crate::manifest::{NOME_DA_ASSINATURA, NOME_DO_ANUNCIO};

#[derive(Deserialize)]
pub(crate) struct Publicacao {
    #[serde(rename = "tag_name")]
    etiqueta: String,
    #[serde(rename = "draft")]
    rascunho: bool,
    #[serde(rename = "prerelease")]
    teste: bool,
    #[serde(rename = "assets")]
    arquivos: Vec<Arquivo>,
}

#[derive(Deserialize)]
struct Arquivo {
    #[serde(rename = "name")]
    nome: String,
    #[serde(rename = "browser_download_url")]
    url: String,
}

pub(crate) struct Candidata {
    pub versao: Version,
    pub anuncio: String,
    pub assinatura: String,
    arquivos: Vec<Arquivo>,
}

impl Candidata {
    fn da_publicacao(publicacao: Publicacao) -> Option<Self> {
        if publicacao.rascunho || publicacao.teste {
            return None;
        }
        let versao = versao_da_etiqueta(&publicacao.etiqueta)?;
        let anuncio = url(&publicacao.arquivos, NOME_DO_ANUNCIO)?.to_owned();
        let assinatura = url(&publicacao.arquivos, NOME_DA_ASSINATURA)?.to_owned();
        Some(Self {
            versao,
            anuncio,
            assinatura,
            arquivos: publicacao.arquivos,
        })
    }

    pub fn url(&self, nome: &str) -> Option<&str> {
        url(&self.arquivos, nome)
    }
}

pub(crate) fn mais_nova(publicacoes: Vec<Publicacao>, atual: &Version) -> Option<Candidata> {
    publicacoes
        .into_iter()
        .filter_map(Candidata::da_publicacao)
        .filter(|candidata| candidata.versao.cmp_precedence(atual).is_gt())
        .max_by(|uma, outra| uma.versao.cmp_precedence(&outra.versao))
}

fn versao_da_etiqueta(etiqueta: &str) -> Option<Version> {
    let numero = etiqueta.strip_prefix('v').unwrap_or(etiqueta);
    Version::parse(numero)
        .ok()
        .filter(|versao| versao.pre.is_empty())
}

fn url<'a>(arquivos: &'a [Arquivo], nome: &str) -> Option<&'a str> {
    arquivos
        .iter()
        .find(|arquivo| arquivo.nome == nome)
        .map(|arquivo| arquivo.url.as_str())
}

#[cfg(test)]
mod testes {
    use semver::Version;

    use super::{Arquivo, Publicacao, mais_nova};
    use crate::manifest::{NOME_DA_ASSINATURA, NOME_DO_ANUNCIO};

    fn completa(etiqueta: &str) -> Publicacao {
        Publicacao {
            etiqueta: etiqueta.to_owned(),
            rascunho: false,
            teste: false,
            arquivos: [NOME_DO_ANUNCIO, NOME_DA_ASSINATURA]
                .map(|nome| Arquivo {
                    nome: nome.to_owned(),
                    url: format!("/{nome}"),
                })
                .into(),
        }
    }

    fn escolhida(publicacoes: Vec<Publicacao>, atual: &str) -> Option<String> {
        let atual = Version::parse(atual).expect("a versão do teste é válida");
        mais_nova(publicacoes, &atual).map(|candidata| candidata.versao.to_string())
    }

    #[test]
    fn a_maior_versao_ganha_da_ultima_publicada() {
        let publicadas = ["v0.4.10", "v0.5.0", "v0.4.9"].map(completa).into();
        assert_eq!(escolhida(publicadas, "0.4.9").as_deref(), Some("0.5.0"));
    }

    #[test]
    fn dez_e_maior_que_nove() {
        let publicadas = ["v0.4.9", "v0.4.10"].map(completa).into();
        assert_eq!(escolhida(publicadas, "0.4.9").as_deref(), Some("0.4.10"));
    }

    #[test]
    fn mesma_versao_com_outro_numero_de_montagem_nao_e_nova() {
        assert_eq!(escolhida(vec![completa("v1.0.0+2")], "1.0.0+1"), None);
    }

    #[test]
    fn versao_final_e_oferecida_a_quem_usa_a_de_teste() {
        let publicadas = vec![completa("v1.0.0")];
        assert_eq!(
            escolhida(publicadas, "1.0.0-teste.3").as_deref(),
            Some("1.0.0")
        );
    }

    #[test]
    fn rascunho_e_versao_de_teste_ficam_de_fora() {
        let rascunho = Publicacao {
            rascunho: true,
            ..completa("v2.0.0")
        };
        let teste = Publicacao {
            teste: true,
            ..completa("v2.0.0")
        };
        let teste_so_no_numero = completa("v2.0.0-beta.1");
        assert_eq!(
            escolhida(vec![rascunho, teste, teste_so_no_numero], "1.0.0"),
            None
        );
    }

    #[test]
    fn publicacao_ainda_sem_os_arquivos_nao_esconde_a_anterior() {
        let incompleta = Publicacao {
            arquivos: Vec::new(),
            ..completa("v3.0.0")
        };
        let publicadas = vec![incompleta, completa("v2.0.0"), completa("semana-boa")];
        assert_eq!(escolhida(publicadas, "1.0.0").as_deref(), Some("2.0.0"));
    }
}
