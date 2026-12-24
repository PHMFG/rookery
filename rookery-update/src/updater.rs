use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use minisign_verify::PublicKey;
use semver::Version;

use crate::address::Endereco;
use crate::download::{self, avisar};
use crate::github_release::{Candidata, Publicacao, mais_nova};
use crate::identity::{Identidade, Selo, exigir_mesmo_app, identificador};
use crate::manifest::Anuncio;
use crate::network::Rede;
use crate::state::Estado;
use crate::workshop::{self, Oficina};
use crate::{Andamento, Erro, Novidade, Pronta, archive, swap};

const MAIOR_LISTA: u64 = 16 * 1024 * 1024;
const MAIOR_ANUNCIO: u64 = 256 * 1024;
const MAIOR_ASSINATURA: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct Ajustes<'a> {
    pub endereco: &'a str,
    pub versao: &'a str,
    pub chave: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ocasiao {
    AoAbrir,
    DeRotina,
}

#[derive(Clone, Debug)]
pub enum Procura {
    Nova(Box<Novidade>),
    EmDia,
    Adiada,
    CedoDemais,
    SemResposta,
}

#[derive(Clone, Debug)]
pub struct Atualizador {
    app: PathBuf,
    versao: Version,
    chave: PublicKey,
    endereco: Endereco,
    rede: Rede,
    estado: Estado,
}

impl Atualizador {
    pub fn novo(ajustes: &Ajustes<'_>, estado: impl Into<PathBuf>) -> Result<Self, Erro> {
        let programa = std::env::current_exe().map_err(|_| Erro::ForaDeUmApp)?;
        let app = programa
            .ancestors()
            .find(|pasta| pasta.extension().is_some_and(|extensao| extensao == "app"))
            .ok_or(Erro::ForaDeUmApp)?;
        Self::do_app(app, ajustes, estado)
    }

    pub fn do_app(
        app: &Path,
        ajustes: &Ajustes<'_>,
        estado: impl Into<PathBuf>,
    ) -> Result<Self, Erro> {
        let endereco = Endereco::ler(ajustes.endereco)?;
        Ok(Self {
            app: app.canonicalize().map_err(Erro::arquivo(app))?,
            versao: Version::parse(ajustes.versao)
                .map_err(|_| Erro::VersaoInvalida(ajustes.versao.to_owned()))?,
            chave: PublicKey::from_base64(ajustes.chave.trim()).map_err(|_| Erro::ChaveInvalida)?,
            rede: Rede::nova(&endereco),
            endereco,
            estado: Estado::novo(estado.into()),
        })
    }

    pub fn procurar(&self, ocasiao: Ocasiao, agora: SystemTime) -> Result<Procura, Erro> {
        if self.estado.adiado(agora) {
            return Ok(Procura::Adiada);
        }
        if ocasiao == Ocasiao::DeRotina && !self.estado.esta_na_hora(agora) {
            return Ok(Procura::CedoDemais);
        }
        let encontrada = match self.consultar() {
            Err(Erro::SemResposta(_)) => return Ok(Procura::SemResposta),
            encontrada => encontrada?,
        };
        self.estado.anotar_procura(agora)?;
        Ok(encontrada.map_or(Procura::EmDia, |novidade| Procura::Nova(Box::new(novidade))))
    }

    pub fn adiar(&self, agora: SystemTime) -> Result<(), Erro> {
        self.estado.adiar(agora)
    }

    pub fn baixar(
        &self,
        novidade: &Novidade,
        mut acompanhar: impl FnMut(Andamento) -> ControlFlow<()>,
    ) -> Result<Pronta, Erro> {
        let oficina = Oficina::montar(&self.app, &self.estado)?;
        match self.preparar(novidade, &oficina, &mut acompanhar) {
            Ok(novo) => Ok(Pronta {
                app: self.app.clone(),
                novo,
                estado: self.estado.clone(),
                oficina,
            }),
            Err(causa) => {
                oficina.desmontar().ok();
                Err(causa)
            }
        }
    }

    pub fn limpar_sobras(&self) -> Result<(), Erro> {
        workshop::limpar(&self.app, &self.estado)
    }

    pub fn receber_texto(&self) -> Result<Option<String>, Erro> {
        self.estado.receber_texto()
    }

    fn consultar(&self) -> Result<Option<Novidade>, Erro> {
        let lista = self
            .rede
            .consultar(&self.endereco.publicacoes(), MAIOR_LISTA)?;
        let publicacoes: Vec<Publicacao> = serde_json::from_slice(&lista)
            .map_err(|causa| Erro::AnuncioIlegivel(causa.to_string()))?;
        mais_nova(publicacoes, &self.versao)
            .map(|candidata| self.conferir(&candidata))
            .transpose()
    }

    fn conferir(&self, candidata: &Candidata) -> Result<Novidade, Erro> {
        let dados = self.arquivo(&candidata.anuncio, MAIOR_ANUNCIO)?;
        let assinatura = self.arquivo(&candidata.assinatura, MAIOR_ASSINATURA)?;
        let novidade =
            Anuncio::conferir(&dados, &assinatura, &self.chave)?.em_novidade(candidata)?;
        self.recusar_outro_servidor(&novidade.url)?;
        exigir_mesmo_app(
            &identificador(&self.app)?,
            &novidade.identidade.identificador,
        )?;
        Ok(novidade)
    }

    fn arquivo(&self, url: &str, limite: u64) -> Result<Vec<u8>, Erro> {
        self.recusar_outro_servidor(url)?;
        self.rede.consultar(url, limite)
    }

    fn recusar_outro_servidor(&self, url: &str) -> Result<(), Erro> {
        if self.endereco.aceita(url) {
            Ok(())
        } else {
            Err(Erro::AnuncioIlegivel(format!(
                "{url} fica em outro servidor"
            )))
        }
    }

    fn preparar(
        &self,
        novidade: &Novidade,
        oficina: &Oficina,
        acompanhar: &mut impl FnMut(Andamento) -> ControlFlow<()>,
    ) -> Result<PathBuf, Erro> {
        download::baixar(&self.rede, novidade, &oficina.pacote(), acompanhar)?;
        avisar(acompanhar, Andamento::Extraindo)?;
        let novo = archive::extrair(&oficina.pacote(), &oficina.extraido())?;
        avisar(acompanhar, Andamento::Conferindo)?;
        novidade
            .identidade
            .exigir_igual(&Identidade::do_app(&novo)?)?;
        exigir_mesmo_app(
            &identificador(&self.app)?,
            &novidade.identidade.identificador,
        )?;
        Selo::do_app(&self.app)?.exigir(&novo)?;
        avisar(acompanhar, Andamento::Gravando)?;
        swap::gravar(&novo)?;
        Ok(novo)
    }
}
