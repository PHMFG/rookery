use std::io::Read;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

use crate::Error;
use crate::address::Address;

const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = concat!("rookery-update/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Debug)]
pub(crate) struct Network {
    fetch_agent: Agent,
    download: Agent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Protocol {
    HttpsOnly,
    PlainAllowed,
}

impl Network {
    pub fn new(address: &Address) -> Self {
        let protocol = match address {
            Address::GitHub { .. } => Protocol::HttpsOnly,
            Address::ThisMac { .. } => Protocol::PlainAllowed,
        };
        Self::with(protocol, &RootCerts::PlatformVerifier)
    }

    fn with(protocol: Protocol, roots: &RootCerts) -> Self {
        Self {
            fetch_agent: build_agent(protocol, roots, Some(FETCH_TIMEOUT)),
            download: build_agent(protocol, roots, None),
        }
    }

    pub fn fetch(&self, url: &str, limit: u64) -> Result<Vec<u8>, Error> {
        let mut data = Vec::new();
        open(&self.fetch_agent, url)?
            .take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|cause| Error::NoResponse(cause.to_string()))?;
        if data.len() as u64 > limit {
            Err(Error::ResponseTooLarge { limit })
        } else {
            Ok(data)
        }
    }

    pub fn download(&self, url: &str) -> Result<impl Read + use<>, Error> {
        open(&self.download, url)
    }
}

fn build_agent(protocol: Protocol, roots: &RootCerts, total: Option<Duration>) -> Agent {
    let tls = TlsConfig::builder().root_certs(roots.clone()).build();
    let config = Agent::config_builder()
        .user_agent(USER_AGENT)
        .tls_config(tls)
        .timeout_global(total)
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(IDLE_TIMEOUT));
    match protocol {
        Protocol::HttpsOnly => config.https_only(true),
        Protocol::PlainAllowed => config.proxy(None),
    }
    .build()
    .into()
}

fn open(agent: &Agent, url: &str) -> Result<impl Read + use<>, Error> {
    let response = agent.get(url).call().map_err(translate_error)?;
    Ok(response
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .reader())
}

fn translate_error(cause: ureq::Error) -> Error {
    match cause {
        ureq::Error::StatusCode(408 | 429 | 403 | 500..=599) => {
            Error::NoResponse(cause.to_string())
        }
        ureq::Error::StatusCode(code) => Error::Rejected { code },
        _ => Error::NoResponse(cause.to_string()),
    }
}

#[cfg(test)]
mod tests {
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

    use super::{Network, Protocol};
    use crate::Error;

    struct Encrypted {
        certificate: Vec<u8>,
        url: String,
    }

    fn generate_certificate(folder: &Path) {
        let request = "[req]\ndistinguished_name=n\nx509_extensions=e\nprompt=no\n[n]\nCN=localhost\n[e]\nsubjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n";
        std::fs::write(folder.join("request"), request).expect("the request is written");
        let output = Command::new("/usr/bin/openssl")
            .current_dir(folder)
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
            ])
            .args([
                "-config",
                "request",
                "-keyout",
                "key",
                "-out",
                "certificate",
            ])
            .output()
            .expect("openssl exists on macOS");
        assert!(
            output.status.success(),
            "openssl did not create the certificate"
        );
    }

    fn encrypted_server(response: &'static str) -> Encrypted {
        let folder = tempfile::tempdir().expect("the temporary folder opens");
        generate_certificate(folder.path());
        let certificate = CertificateDer::from_pem_file(folder.path().join("certificate"))
            .expect("the certificate is read");
        let key = PrivateKeyDer::from_pem_file(folder.path().join("key")).expect("the key is read");
        let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .expect("the default protocols work")
            .with_no_client_auth()
            .with_single_cert(vec![certificate.clone()], key)
            .expect("the certificate matches the key");
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").expect("there is a free port");
        let port = listener.local_addr().expect("the port was opened").port();
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let session =
                    ServerConnection::new(Arc::clone(&config)).expect("the settings are valid");
                let mut tls_stream = StreamOwned::new(session, connection);
                let mut request = [0; 4096];
                if tls_stream.read(&mut request).is_ok() {
                    tls_stream.write_all(response.as_bytes()).ok();
                    tls_stream.conn.send_close_notify();
                    tls_stream.flush().ok();
                }
            }
        });
        Encrypted {
            certificate: certificate.to_vec(),
            url: format!("https://localhost:{port}/"),
        }
    }

    fn trusting_only(server: &Encrypted) -> RootCerts {
        RootCerts::from([Certificate::from_der(&server.certificate).to_owned()])
    }

    #[test]
    fn an_encrypted_connection_with_a_known_certificate_works() {
        let server = encrypted_server("HTTP/1.1 200 x\r\nContent-Length: 2\r\n\r\nhi");
        let network = Network::with(Protocol::HttpsOnly, &trusting_only(&server));
        assert_eq!(network.fetch(&server.url, 10).unwrap(), b"hi");
    }

    #[test]
    fn a_certificate_the_mac_does_not_know_is_rejected() {
        let server = encrypted_server("HTTP/1.1 200 x\r\nContent-Length: 2\r\n\r\nhi");
        let network = Network::with(Protocol::HttpsOnly, &RootCerts::PlatformVerifier);
        let error = network.fetch(&server.url, 10).unwrap_err();
        assert!(matches!(error, Error::NoResponse(cause) if cause.contains("certificate")));
    }

    #[test]
    fn a_redirect_to_an_unencrypted_url_is_rejected() {
        let server = encrypted_server(
            "HTTP/1.1 302 x\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n",
        );
        let network = Network::with(Protocol::HttpsOnly, &trusting_only(&server));
        let error = network.fetch(&server.url, 10).unwrap_err();
        assert!(matches!(error, Error::NoResponse(cause) if cause.contains("https only")));
    }
}
