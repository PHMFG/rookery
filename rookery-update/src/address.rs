use crate::Erro;

const GITHUB: &str = "https://github.com/";
const ESTE_MAC: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Endereco {
    GitHub { dono: String, projeto: String },
    EsteMac { base: String },
}

impl Endereco {
    pub fn ler(texto: &str) -> Result<Self, Erro> {
        let limpo = texto.trim().trim_end_matches('/');
        do_github(limpo)
            .or_else(|| deste_mac(limpo))
            .ok_or_else(|| Erro::EnderecoInvalido(texto.to_owned()))
    }

    pub fn publicacoes(&self) -> String {
        match self {
            Self::GitHub { dono, projeto } => {
                format!("https://api.github.com/repos/{dono}/{projeto}/releases?per_page=100")
            }
            Self::EsteMac { base } => format!("{base}/releases"),
        }
    }

    pub fn aceita(&self, url: &str) -> bool {
        match self {
            Self::GitHub { .. } => url.starts_with(GITHUB),
            Self::EsteMac { base } => url
                .strip_prefix(base.as_str())
                .is_some_and(|resto| resto.starts_with('/')),
        }
    }
}

fn do_github(texto: &str) -> Option<Endereco> {
    let (dono, projeto) = texto.strip_prefix(GITHUB)?.split_once('/')?;
    let projeto = projeto.strip_suffix(".git").unwrap_or(projeto);
    (nome_simples(dono) && nome_simples(projeto)).then(|| Endereco::GitHub {
        dono: dono.to_owned(),
        projeto: projeto.to_owned(),
    })
}

fn nome_simples(nome: &str) -> bool {
    !nome.is_empty()
        && !nome.starts_with('.')
        && nome
            .chars()
            .all(|letra| letra.is_ascii_alphanumeric() || matches!(letra, '-' | '_' | '.'))
}

fn deste_mac(texto: &str) -> Option<Endereco> {
    let servidor = texto.strip_prefix("http://")?.split('/').next()?;
    let (maquina, porta) = servidor.rsplit_once(':')?;
    let porta_valida = porta.parse::<u16>().is_ok();
    (ESTE_MAC.contains(&maquina) && porta_valida).then(|| Endereco::EsteMac {
        base: texto.to_owned(),
    })
}

#[cfg(test)]
mod testes {
    use super::Endereco;

    #[test]
    fn repositorio_do_github_vira_o_endereco_das_publicacoes() {
        for texto in [
            "https://github.com/dono/projeto",
            "https://github.com/dono/projeto/",
            "https://github.com/dono/projeto.git",
        ] {
            assert_eq!(
                Endereco::ler(texto).unwrap().publicacoes(),
                "https://api.github.com/repos/dono/projeto/releases?per_page=100"
            );
        }
    }

    #[test]
    fn endereco_sem_criptografia_so_serve_para_este_mac() {
        assert!(Endereco::ler("http://127.0.0.1:8080").is_ok());
        for texto in [
            "",
            "dono/projeto",
            "http://github.com/dono/projeto",
            "http://exemplo.com:80",
            "http://127.0.0.1:80@exemplo.com",
            "http://127.0.0.1.exemplo.com:80",
            "https://exemplo.com/dono/projeto",
            "https://github.com/dono",
            "https://github.com/dono/projeto/releases",
            "https://github.com/../projeto",
            "https://github.com/dono/projeto?x=1",
        ] {
            assert!(Endereco::ler(texto).is_err(), "aceitou {texto}");
        }
    }

    #[test]
    fn arquivo_publicado_em_outro_lugar_e_recusado() {
        let github = Endereco::ler("https://github.com/dono/projeto").unwrap();
        assert!(github.aceita("https://github.com/dono/projeto/releases/download/v1/a.zip"));
        assert!(!github.aceita("https://github.com.exemplo.com/a.zip"));
        assert!(!github.aceita("http://github.com/dono/projeto/a.zip"));
        let local = Endereco::ler("http://127.0.0.1:80").unwrap();
        assert!(local.aceita("http://127.0.0.1:80/a.zip"));
        assert!(!local.aceita("http://127.0.0.1:8080/a.zip"));
    }
}
