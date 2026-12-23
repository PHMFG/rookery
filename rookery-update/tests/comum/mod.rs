mod app;
mod servidor;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use minisign::{KeyAlgorithm, KeyPair};
use rookery_update::{
    Ajustes, Atualizador, NOME_DA_ASSINATURA, NOME_DO_ANUNCIO, Novidade, Ocasiao, Procura,
    descrever, empacotar,
};
use serde_json::{Value, json};
use tempfile::TempDir;

pub use app::{IDENTIFICADOR, Retrato, montar_app, retratar};
pub use servidor::{Resposta, Servidor};

pub const ATUAL: &str = "1.0.0";
pub const NOVA: &str = "2.0.0";

pub struct Bancada {
    pasta: TempDir,
    chave: KeyPair,
    publicacoes: Mutex<Vec<Value>>,
    pub servidor: Servidor,
}

pub struct Remessa {
    pub etiqueta: String,
    pub arquivo: String,
    pub pacote: Vec<u8>,
    pub anuncio: Vec<u8>,
    pub assinatura: Vec<u8>,
    pub rascunho: bool,
    pub teste: bool,
}

impl Bancada {
    pub fn nova() -> Self {
        let bancada = Self {
            pasta: tempfile::tempdir().expect("a pasta temporária abre"),
            chave: par_de_chaves(),
            publicacoes: Mutex::default(),
            servidor: Servidor::abrir(),
        };
        montar_app(&bancada.app(), IDENTIFICADOR, ATUAL);
        bancada.anunciar_lista();
        bancada
    }

    pub fn caminho(&self) -> PathBuf {
        self.pasta
            .path()
            .canonicalize()
            .expect("a pasta temporária existe")
    }

    pub fn app(&self) -> PathBuf {
        let pasta = self.pasta.path().join("Aplicativos");
        fs::create_dir_all(&pasta).expect("a pasta de aplicativos é criada");
        pasta
            .canonicalize()
            .expect("a pasta de aplicativos existe")
            .join("Exemplo.app")
    }

    pub fn estado(&self) -> PathBuf {
        self.caminho().join("estado")
    }

    pub fn chave_publica(&self) -> String {
        self.chave.pk.to_base64()
    }

    pub fn atualizador(&self) -> Atualizador {
        self.atualizador_de(&self.app(), ATUAL)
    }

    pub fn atualizador_de(&self, app: &Path, versao: &str) -> Atualizador {
        let ajustes = Ajustes {
            endereco: &self.servidor.endereco(),
            versao,
            chave: &self.chave_publica(),
        };
        Atualizador::do_app(app, &ajustes, self.estado()).expect("os ajustes do teste servem")
    }

    pub fn novidade(&self) -> Novidade {
        match self
            .atualizador()
            .procurar(Ocasiao::AoAbrir, SystemTime::now())
        {
            Ok(Procura::Nova(novidade)) => *novidade,
            outra => unreachable!("o teste publicou uma versão nova, mas veio {outra:?}"),
        }
    }

    pub fn fabricar(&self, versao: &str) -> PathBuf {
        let app = self
            .caminho()
            .join("fabrica")
            .join(versao)
            .join("Exemplo.app");
        montar_app(&app, IDENTIFICADOR, versao);
        app
    }

    pub fn fabricar_de_novo(&self, versao: &str) -> PathBuf {
        let app = self.caminho().join("conferencia").join(versao);
        if !app.exists() {
            montar_app(&app, IDENTIFICADOR, versao);
        }
        app
    }

    pub fn remessa(&self, app: &Path, versao: &str) -> Remessa {
        let arquivo = format!("Exemplo-{versao}.zip");
        let caminho = self.caminho().join(&arquivo);
        fs::remove_file(&caminho).ok();
        empacotar(app, &caminho).expect("o app do teste cabe em um pacote");
        let anuncio = descrever(&caminho, "Miniaturas em branco corrigidas.")
            .expect("o pacote do teste tem um app inteiro")
            .into_bytes();
        Remessa {
            etiqueta: format!("v{versao}"),
            arquivo,
            pacote: fs::read(&caminho).expect("o pacote foi criado"),
            assinatura: self.assinar(&anuncio),
            anuncio,
            rascunho: false,
            teste: false,
        }
    }

    pub fn remessa_a_mao(&self, identificador: &str, versao: &str, pacote: Vec<u8>) -> Remessa {
        let arquivo = "Exemplo.zip".to_owned();
        let anuncio = json!({
            "identificador": identificador,
            "versao": versao,
            "arquivo": arquivo,
            "tamanho": pacote.len(),
            "impressao": blake3::hash(&pacote).to_string(),
            "novidades": "",
        })
        .to_string()
        .into_bytes();
        Remessa {
            etiqueta: format!("v{versao}"),
            arquivo,
            pacote,
            assinatura: self.assinar(&anuncio),
            anuncio,
            rascunho: false,
            teste: false,
        }
    }

    pub fn assinar(&self, dados: &[u8]) -> Vec<u8> {
        assinar_com(&self.chave, dados)
    }

    pub fn publicar(&self, remessa: Remessa) -> String {
        let pasta = format!("/baixar/{}", remessa.etiqueta);
        let arquivos = [
            (NOME_DO_ANUNCIO, remessa.anuncio),
            (NOME_DA_ASSINATURA, remessa.assinatura),
            (&remessa.arquivo, remessa.pacote),
        ];
        let mut publicados = Vec::new();
        for (nome, dados) in arquivos {
            let caminho = format!("{pasta}/{nome}");
            let url = format!("{}{caminho}", self.servidor.endereco());
            publicados.push(json!({ "name": nome, "browser_download_url": url }));
            self.servidor.responder(&caminho, Resposta::Corpo(dados));
        }
        self.publicacoes
            .lock()
            .expect("nenhum teste caiu")
            .push(json!({
                "tag_name": remessa.etiqueta,
                "draft": remessa.rascunho,
                "prerelease": remessa.teste,
                "assets": publicados,
                "body": "texto que não foi assinado",
            }));
        self.anunciar_lista();
        format!("{pasta}/{}", remessa.arquivo)
    }

    pub fn publicar_versao(&self, versao: &str) -> String {
        let app = self.fabricar(versao);
        self.publicar(self.remessa(&app, versao))
    }

    fn anunciar_lista(&self) {
        let lista = Value::from(self.publicacoes.lock().expect("nenhum teste caiu").clone());
        let corpo = Resposta::Corpo(lista.to_string().into_bytes());
        self.servidor.responder("/releases", corpo);
    }
}

pub fn par_de_chaves() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("o par de chaves é gerado")
}

pub fn assinar_com(chave: &KeyPair, dados: &[u8]) -> Vec<u8> {
    minisign::sign(Some(&chave.pk), &chave.sk, dados, None, None)
        .expect("a chave do teste assina")
        .into_string()
        .into_bytes()
}

pub fn escrever(caminho: &Path, dados: &[u8]) {
    let pasta = caminho.parent().expect("o caminho tem uma pasta");
    fs::create_dir_all(pasta).expect("a pasta do teste é criada");
    fs::File::create(caminho)
        .and_then(|mut arquivo| arquivo.write_all(dados))
        .expect("o arquivo do teste é gravado");
}
