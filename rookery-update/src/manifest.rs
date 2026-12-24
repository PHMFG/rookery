use blake3::Hash;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::Erro;
use crate::github_release::Candidata;
use crate::identity::Identidade;

pub const NOME_DO_ANUNCIO: &str = "atualizacao.json";
pub const NOME_DA_ASSINATURA: &str = "atualizacao.json.minisig";

pub(crate) const MAIOR_PACOTE: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct Anuncio {
    pub identificador: String,
    pub versao: Version,
    pub arquivo: String,
    pub tamanho: u64,
    pub impressao: String,
    pub novidades: String,
}

#[derive(Clone, Debug)]
pub struct Novidade {
    pub(crate) identidade: Identidade,
    pub(crate) url: String,
    pub(crate) tamanho: u64,
    pub(crate) impressao: Hash,
    novidades: String,
}

impl Novidade {
    pub fn versao(&self) -> String {
        self.identidade.versao.to_string()
    }

    pub fn novidades(&self) -> &str {
        &self.novidades
    }

    pub const fn tamanho(&self) -> u64 {
        self.tamanho
    }
}

impl Anuncio {
    pub fn conferir(dados: &[u8], assinatura: &[u8], chave: &PublicKey) -> Result<Self, Erro> {
        let assinatura = std::str::from_utf8(assinatura)
            .ok()
            .and_then(|texto| Signature::decode(texto).ok())
            .ok_or(Erro::AssinaturaInvalida)?;
        chave
            .verify(dados, &assinatura, false)
            .map_err(|_| Erro::AssinaturaInvalida)?;
        serde_json::from_slice(dados).map_err(|causa| Erro::AnuncioIlegivel(causa.to_string()))
    }

    pub fn em_novidade(self, candidata: &Candidata) -> Result<Novidade, Erro> {
        if self.versao != candidata.versao {
            return Err(Erro::VersaoDiferente {
                esperada: candidata.versao.clone(),
                recebida: self.versao,
            });
        }
        if self.tamanho > MAIOR_PACOTE {
            return Err(Erro::RespostaGrande {
                limite: MAIOR_PACOTE,
            });
        }
        let impressao = Hash::from_hex(&self.impressao)
            .map_err(|causa| Erro::AnuncioIlegivel(causa.to_string()))?;
        let url = candidata
            .url(&self.arquivo)
            .ok_or_else(|| Erro::AnuncioIlegivel(format!("falta o arquivo {}", self.arquivo)))?;
        Ok(Novidade {
            url: url.to_owned(),
            identidade: Identidade {
                identificador: self.identificador,
                versao: self.versao,
            },
            tamanho: self.tamanho,
            impressao,
            novidades: self.novidades,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::Anuncio;

    #[test]
    fn campo_que_ainda_nao_existe_nao_impede_a_leitura() {
        let futuro = r#"{"identificador":"com.exemplo.app","versao":"9.0.0","arquivo":"a.zip",
            "tamanho":1,"impressao":"","novidades":"","campo_do_futuro":{"a":[1]}}"#;
        assert!(serde_json::from_str::<Anuncio>(futuro).is_ok());
    }
}
