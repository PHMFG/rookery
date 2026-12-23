use std::io::Read;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

use crate::Erro;
use crate::endereco::Endereco;

const ESPERA_DA_CONSULTA: Duration = Duration::from_secs(15);
const ESPERA_DA_CONEXAO: Duration = Duration::from_secs(15);
const ESPERA_SEM_RECEBER_NADA: Duration = Duration::from_secs(10);
const PROGRAMA: &str = concat!("rookery-update/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Debug)]
pub(crate) struct Rede {
    consulta: Agent,
    download: Agent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Protocolo {
    SoCifrado,
    Aberto,
}

impl Rede {
    pub fn nova(endereco: &Endereco) -> Self {
        let protocolo = match endereco {
            Endereco::GitHub { .. } => Protocolo::SoCifrado,
            Endereco::EsteMac { .. } => Protocolo::Aberto,
        };
        Self::com(protocolo, &RootCerts::PlatformVerifier)
    }

    fn com(protocolo: Protocolo, raizes: &RootCerts) -> Self {
        Self {
            consulta: agente(protocolo, raizes, Some(ESPERA_DA_CONSULTA)),
            download: agente(protocolo, raizes, None),
        }
    }

    pub fn consultar(&self, url: &str, limite: u64) -> Result<Vec<u8>, Erro> {
        let mut dados = Vec::new();
        abrir(&self.consulta, url)?
            .take(limite + 1)
            .read_to_end(&mut dados)
            .map_err(|causa| Erro::SemResposta(causa.to_string()))?;
        if dados.len() as u64 > limite {
            Err(Erro::RespostaGrande { limite })
        } else {
            Ok(dados)
        }
    }

    pub fn baixar(&self, url: &str) -> Result<impl Read + use<>, Erro> {
        abrir(&self.download, url)
    }
}

fn agente(protocolo: Protocolo, raizes: &RootCerts, total: Option<Duration>) -> Agent {
    let cifra = TlsConfig::builder().root_certs(raizes.clone()).build();
    let ajustes = Agent::config_builder()
        .user_agent(PROGRAMA)
        .tls_config(cifra)
        .timeout_global(total)
        .timeout_resolve(Some(ESPERA_DA_CONEXAO))
        .timeout_connect(Some(ESPERA_DA_CONEXAO))
        .timeout_per_read(Some(ESPERA_SEM_RECEBER_NADA));
    match protocolo {
        Protocolo::SoCifrado => ajustes.https_only(true),
        Protocolo::Aberto => ajustes.proxy(None),
    }
    .build()
    .into()
}

fn abrir(agente: &Agent, url: &str) -> Result<impl Read + use<>, Erro> {
    let resposta = agente.get(url).call().map_err(traduzir)?;
    Ok(resposta
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .reader())
}

fn traduzir(causa: ureq::Error) -> Erro {
    match causa {
        ureq::Error::StatusCode(408 | 429 | 403 | 500..=599) => {
            Erro::SemResposta(causa.to_string())
        }
        ureq::Error::StatusCode(codigo) => Erro::Recusado { codigo },
        _ => Erro::SemResposta(causa.to_string()),
    }
}

#[cfg(test)]
mod testes {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::Path;
    use std::process::Command;
    use std::sync::Arc;
    use std::thread;

    use rustls::crypto::aws_lc_rs::default_provider;
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use rustls::{ServerConfig, ServerConnection, StreamOwned};
    use ureq::tls::{Certificate, RootCerts};

    use super::{Protocolo, Rede};
    use crate::Erro;

    struct Cifrado {
        certificado: Vec<u8>,
        endereco: String,
    }

    fn gerar_certificado(pasta: &Path) {
        let pedido = "[req]\ndistinguished_name=n\nx509_extensions=e\nprompt=no\n[n]\nCN=localhost\n[e]\nsubjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n";
        std::fs::write(pasta.join("pedido"), pedido).expect("o pedido é gravado");
        let saida = Command::new("/usr/bin/openssl")
            .current_dir(pasta)
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
            ])
            .args([
                "-config",
                "pedido",
                "-keyout",
                "chave",
                "-out",
                "certificado",
            ])
            .output()
            .expect("o openssl existe no macOS");
        assert!(saida.status.success(), "o openssl não gerou o certificado");
    }

    fn servidor_cifrado(resposta: &'static str) -> Cifrado {
        let pasta = tempfile::tempdir().expect("a pasta temporária abre");
        gerar_certificado(pasta.path());
        let certificado = CertificateDer::from_pem_file(pasta.path().join("certificado"))
            .expect("o certificado é lido");
        let chave =
            PrivateKeyDer::from_pem_file(pasta.path().join("chave")).expect("a chave é lida");
        let ajustes = ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .expect("os protocolos padrão servem")
            .with_no_client_auth()
            .with_single_cert(vec![certificado.clone()], chave)
            .expect("o certificado combina com a chave");
        let ajustes = Arc::new(ajustes);
        let escuta = TcpListener::bind("127.0.0.1:0").expect("há uma porta livre");
        let porta = escuta.local_addr().expect("a porta foi aberta").port();
        thread::spawn(move || {
            for conexao in escuta.incoming().flatten() {
                let sessao =
                    ServerConnection::new(Arc::clone(&ajustes)).expect("os ajustes servem");
                let mut cifrada = StreamOwned::new(sessao, conexao);
                let mut pedido = [0; 4096];
                if cifrada.read(&mut pedido).is_ok() {
                    cifrada.write_all(resposta.as_bytes()).ok();
                    cifrada.conn.send_close_notify();
                    cifrada.flush().ok();
                }
            }
        });
        Cifrado {
            certificado: certificado.to_vec(),
            endereco: format!("https://localhost:{porta}/"),
        }
    }

    fn so_confia_em(servidor: &Cifrado) -> RootCerts {
        RootCerts::from([Certificate::from_der(&servidor.certificado).to_owned()])
    }

    #[test]
    fn conexao_cifrada_com_certificado_conhecido_funciona() {
        let servidor = servidor_cifrado("HTTP/1.1 200 x\r\nContent-Length: 2\r\n\r\noi");
        let rede = Rede::com(Protocolo::SoCifrado, &so_confia_em(&servidor));
        assert_eq!(rede.consultar(&servidor.endereco, 10).unwrap(), b"oi");
    }

    #[test]
    fn certificado_que_o_mac_nao_conhece_e_recusado() {
        let servidor = servidor_cifrado("HTTP/1.1 200 x\r\nContent-Length: 2\r\n\r\noi");
        let rede = Rede::com(Protocolo::SoCifrado, &RootCerts::PlatformVerifier);
        let erro = rede.consultar(&servidor.endereco, 10).unwrap_err();
        assert!(matches!(erro, Erro::SemResposta(causa) if causa.contains("certificate")));
    }

    #[test]
    fn desvio_para_endereco_sem_criptografia_e_recusado() {
        let servidor = servidor_cifrado(
            "HTTP/1.1 302 x\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n",
        );
        let rede = Rede::com(Protocolo::SoCifrado, &so_confia_em(&servidor));
        let erro = rede.consultar(&servidor.endereco, 10).unwrap_err();
        assert!(matches!(erro, Erro::SemResposta(causa) if causa.contains("https only")));
    }
}
