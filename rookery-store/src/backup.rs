use std::fs::{self, File, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::calendar::dia_escrito;
use crate::connection::{
    ESPERA_DO_EXAME, agora, caminho_das_miniaturas, caminho_do_banco, em_milissegundos,
    ensinar_funcoes, esta_danificado, exigir_leitura, usar_sozinho,
};
use crate::database::Banco;
use crate::parallel::{Progresso, em_paralelo};
use crate::reader::{Acao, identidade};
use crate::{
    Biblioteca, BibliotecaId, Efeito, Erro, Impressao, ItemId, Leitor, disk_space, migration,
    original,
};

const DIAS_GUARDADOS: usize = 7;
const PREFIXO_DO_DIA: &str = "dia-";
const PREFIXO_DO_DANIFICADO: &str = "danificado-";
const BANCO_INCOMPLETO: &str = "rookery.copiando";
const PASTA_DOS_APPS: &str = "apps";
const TABELAS_COM_CONTEUDO: [&str; 6] = [
    "item",
    "pasta",
    "etiqueta",
    "consulta_salva",
    "anotacao",
    "dado",
];
const TENTATIVAS_DE_COPIA: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copiado {
    pub originais: usize,
    pub bytes: u64,
    pub faltando: usize,
    pub alterados: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopiaDoBanco {
    pub caminho: PathBuf,
    pub feita_em: i64,
    pub itens: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Volta {
    Copia(CopiaDoBanco),
    CopiaVazia(PathBuf),
    BancoNovo,
}

struct ConteudoGuardado {
    impressao: Impressao,
    extensao: String,
    bytes: u64,
}

impl ConteudoGuardado {
    fn em(&self, pasta: &Path) -> PathBuf {
        original::caminho(pasta, self.impressao, &self.extensao)
    }

    fn inteiro_em(&self, pasta: &Path) -> bool {
        original::inteiro(&self.em(pasta), self.impressao, self.bytes)
    }
}

impl Biblioteca {
    pub fn copiar_o_dia(&self) -> Result<Option<PathBuf>, Erro> {
        let nome = format!("{PREFIXO_DO_DIA}{}.db", dia_escrito(agora())?);
        let destino = caminho_das_copias(&self.pasta).join(nome);
        if destino.exists() {
            return Ok(None);
        }
        if self.efeito == Efeito::Simular {
            return Ok(Some(destino));
        }
        let copias = pasta_das_copias(&self.pasta)?;
        copiar_banco(&self.conexao, &destino)?;
        let mut antigas = copias_que_comecam(&copias, PREFIXO_DO_DIA)?;
        if antigas.len() > DIAS_GUARDADOS {
            antigas.retain(|copia| self.reconhece(copia));
        }
        antigas.sort();
        let sobram = antigas.len().saturating_sub(DIAS_GUARDADOS);
        let fica = ultima_com_conteudo(&antigas);
        antigas.truncate(sobram);
        antigas.retain(|copia| Some(copia) != fica.as_ref());
        for antiga in antigas {
            match fs::remove_file(&antiga) {
                Err(causa) if causa.kind() != io::ErrorKind::NotFound => {
                    return Err(Erro::arquivo(&antiga)(causa));
                }
                _ => {}
            }
        }
        Ok(Some(destino))
    }

    fn reconhece(&self, copia: &Path) -> bool {
        abrir_copia(copia)
            .and_then(|copia| identidade(&copia))
            .is_ok_and(|dela| dela == self.id())
    }

    pub fn copiar_tudo(&self, destino: &Path, progresso: Progresso<'_>) -> Result<Copiado, Erro> {
        let dentro = real(&self.pasta)?;
        exigir_destino_livre(&dentro, destino)?;
        if self.efeito == Efeito::Simular {
            return self.medir_copia();
        }
        fs::create_dir_all(destino).map_err(Erro::arquivo(destino))?;
        let fora = real(destino)?;
        let incompleto = fora.join(BANCO_INCOMPLETO);
        copiar_banco(&self.conexao, &incompleto)?;
        let conteudos = conteudos(&abrir_copia(&incompleto)?)?;
        let copiado = copiar_originais(&dentro, &fora, &conteudos, Efeito::Gravar, progresso)?;
        copiar_miniaturas(&dentro, &fora)?;
        copiar_dados_dos_apps(&dentro.join(PASTA_DOS_APPS), &fora.join(PASTA_DOS_APPS))?;
        let banco = caminho_do_banco(&fora);
        fs::rename(&incompleto, &banco).map_err(Erro::arquivo(&banco))?;
        Ok(copiado)
    }

    fn medir_copia(&self) -> Result<Copiado, Erro> {
        let (presentes, faltando): (Vec<_>, Vec<_>) = conteudos(&self.conexao)?
            .into_iter()
            .map(|conteudo| fs::metadata(conteudo.em(&self.pasta)))
            .partition(Result::is_ok);
        Ok(Copiado {
            originais: presentes.len(),
            bytes: presentes.iter().flatten().map(Metadata::len).sum(),
            faltando: faltando.len(),
            alterados: 0,
        })
    }
}

pub fn restaurar(
    pasta: &Path,
    copia: &Path,
    efeito: Efeito,
    progresso: Progresso<'_>,
) -> Result<Copiado, Erro> {
    let atual = caminho_do_banco(pasta);
    if matches!(Banco::em(pasta, ESPERA_DO_EXAME)?, Banco::Ausente) {
        return Err(Erro::BibliotecaNaoEncontrada {
            caminho: pasta.to_path_buf(),
        });
    }
    let inteira = copia.is_dir();
    let banco = if inteira {
        caminho_do_banco(copia)
    } else {
        copia.to_path_buf()
    };
    if original::mesmo_arquivo(&banco, &atual) {
        return Err(Erro::CopiaDentroDaBiblioteca);
    }
    let conexao = conferir_copia(&banco)?;
    let _sozinho = usar_sozinho(pasta)?;
    let conteudos = conteudos(&conexao)?;
    if efeito == Efeito::Simular {
        return if inteira {
            copiar_originais(copia, pasta, &conteudos, efeito, progresso)
        } else {
            Ok(contar_faltas(pasta, &conteudos))
        };
    }
    guardar_como_der(pasta)?;
    if !inteira {
        trocar_banco(pasta, &conexao)?;
        return Ok(contar_faltas(pasta, &conteudos));
    }
    let copiado = copiar_originais(copia, pasta, &conteudos, efeito, progresso)?;
    let trocados = trocar_dados_dos_apps(copia, pasta)?;
    if let Err(erro) = trocar_banco(pasta, &conexao) {
        trocados.voltar()?;
        return Err(erro);
    }
    Ok(copiado)
}

fn guardar_como_der(pasta: &Path) -> Result<(), Erro> {
    if !matches!(Banco::em(pasta, ESPERA_DO_EXAME)?, Banco::Nascido) {
        return guardar_o_danificado(pasta).map(drop);
    }
    match guardar_o_atual(pasta, "antes-de-voltar") {
        Err(Erro::Banco(causa)) if esta_danificado(&causa) => guardar_o_danificado(pasta).map(drop),
        guardado => guardado.map(drop),
    }
}

fn contar_faltas(pasta: &Path, conteudos: &[ConteudoGuardado]) -> Copiado {
    Copiado {
        faltando: conteudos
            .iter()
            .filter(|conteudo| !conteudo.em(pasta).is_file())
            .count(),
        ..Copiado::default()
    }
}

fn caminho_das_copias(pasta: &Path) -> PathBuf {
    pasta.join("copias")
}

pub(crate) fn pasta_das_copias(pasta: &Path) -> Result<PathBuf, Erro> {
    let copias = caminho_das_copias(pasta);
    fs::create_dir_all(&copias).map_err(Erro::arquivo(&copias))?;
    Ok(copias)
}

pub(crate) fn copiar_banco(conexao: &Connection, destino: &Path) -> Result<(), Erro> {
    let provisorio = ao_lado(destino);
    let copiado = copiar_banco_para(conexao, destino, &provisorio);
    if copiado.is_err() {
        let _nunca_existiu = fs::remove_file(&provisorio);
    }
    copiado
}

pub(crate) fn guardar_antes_de_atualizar(
    conexao: &Connection,
    pasta: &Path,
    versao: u32,
) -> Result<(), Erro> {
    let copias = pasta_das_copias(pasta)?;
    let prefixo = format!("rookery-v{versao}");
    let anteriores = copias_que_comecam(&copias, &prefixo)?;
    if anteriores.is_empty() {
        return copiar_banco(conexao, &copias.join(format!("{prefixo}.db")));
    }
    let nova = copias.join(format!("{prefixo}-{}.db", agora()));
    copiar_banco(conexao, &nova)?;
    let conteudo = original::calcular(&nova)?;
    if anteriores
        .iter()
        .any(|anterior| original::calcular(anterior).is_ok_and(|dela| dela == conteudo))
    {
        fs::remove_file(&nova).map_err(Erro::arquivo(&nova))?;
    }
    Ok(())
}

fn copiar_banco_para(conexao: &Connection, destino: &Path, provisorio: &Path) -> Result<(), Erro> {
    let pasta = destino.parent().unwrap_or(destino);
    let paginas: u64 = conexao.query_row("PRAGMA main.page_count", [], |linha| linha.get(0))?;
    let tamanho: u64 = conexao.query_row("PRAGMA main.page_size", [], |linha| linha.get(0))?;
    disk_space::exigir(pasta, paginas * tamanho)?;
    conexao.execute("VACUUM main INTO ?1", [provisorio.to_string_lossy()])?;
    File::open(provisorio)
        .and_then(|arquivo| arquivo.sync_all())
        .map_err(Erro::arquivo(provisorio))?;
    fs::rename(provisorio, destino).map_err(Erro::arquivo(destino))
}

fn ao_lado(destino: &Path) -> PathBuf {
    let nome = destino.file_name().unwrap_or_default().to_string_lossy();
    destino.with_file_name(format!(".{nome}-{}.copiando", ItemId::novo()))
}

pub(crate) fn guardar_o_atual(pasta: &Path, motivo: &str) -> Result<PathBuf, Erro> {
    let destino = pasta_das_copias(pasta)?.join(format!("{motivo}-{}.db", agora()));
    let conexao = Connection::open(caminho_do_banco(pasta))?;
    copiar_banco(&conexao, &destino)?;
    Ok(destino)
}

pub(crate) fn guardar_o_danificado(pasta: &Path) -> Result<Option<PathBuf>, Erro> {
    let nome = format!("{PREFIXO_DO_DANIFICADO}{}.db", agora());
    let guardado = pasta_das_copias(pasta)?.join(nome);
    for anexo in ["", "-wal"] {
        let de = com_final(&caminho_do_banco(pasta), anexo);
        if de.exists() {
            fs::copy(&de, com_final(&guardado, anexo)).map_err(Erro::arquivo(&de))?;
        }
    }
    Ok(guardado.is_file().then_some(guardado))
}

pub(crate) fn por_miniaturas_de_lado(pasta: &Path) -> Result<PathBuf, Erro> {
    let miniaturas = caminho_das_miniaturas(pasta);
    let nome = format!("{PREFIXO_DO_DANIFICADO}miniaturas-{}.db", agora());
    let de_lado = pasta_das_copias(pasta)?.join(nome);
    for anexo in ["-shm", "-wal", ""] {
        let de = com_final(&miniaturas, anexo);
        if de.exists() {
            fs::rename(&de, com_final(&de_lado, anexo)).map_err(Erro::arquivo(&de))?;
        }
    }
    Ok(de_lado)
}

pub(crate) fn apagar_miniaturas_de_lado(de_lado: &Path) -> Result<(), Erro> {
    for anexo in ["-shm", "-wal", ""] {
        let de = com_final(de_lado, anexo);
        if de.exists() {
            fs::remove_file(&de).map_err(Erro::arquivo(&de))?;
        }
    }
    Ok(())
}

fn com_final(caminho: &Path, anexo: &str) -> PathBuf {
    let mut nome = caminho.as_os_str().to_owned();
    nome.push(anexo);
    PathBuf::from(nome)
}

pub(crate) fn trocar_banco(pasta: &Path, novo: &Connection) -> Result<(), Erro> {
    let banco = caminho_do_banco(pasta);
    let provisorio = pasta.join("rookery.novo");
    copiar_banco(novo, &provisorio)?;
    avisar_que_voltou(&provisorio, &banco)?;
    if let Ok(atual) = Connection::open(&banco) {
        let _ = atual.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }
    for anexo in ["-wal", "-shm"] {
        let anexo = com_final(&banco, anexo);
        if anexo.exists() {
            fs::remove_file(&anexo).map_err(Erro::arquivo(&anexo))?;
        }
    }
    fs::rename(&provisorio, &banco).map_err(Erro::arquivo(&banco))
}

fn avisar_que_voltou(novo: &Path, atual: &Path) -> Result<(), Erro> {
    let de_antes = ultimo_aviso(atual).unwrap_or_else(|_| agora());
    let mut conexao = Connection::open(novo)?;
    let transacao = conexao.transaction()?;
    let do_novo: i64 =
        transacao.query_row("SELECT ifnull(max(numero), 0) FROM mudanca", [], |linha| {
            linha.get(0)
        })?;
    let proximo = de_antes.max(do_novo) + 1;
    let quando = agora();
    transacao.execute(
        "INSERT INTO mudanca (numero, item, acao, em) VALUES (?1, zeroblob(16), ?2, ?3)",
        params![proximo, Acao::Restaurou.codigo(), quando],
    )?;
    for item in itens_que_mudaram(&transacao, atual).unwrap_or_default() {
        transacao.execute(
            "INSERT INTO mudanca (item, acao, em) VALUES (?1, ?2, ?3)",
            params![item, Acao::Trocou.codigo(), quando],
        )?;
    }
    transacao.commit()?;
    Ok(())
}

fn ultimo_aviso(banco: &Path) -> Result<i64, Erro> {
    let conexao = Connection::open(banco)?;
    let numero: Option<i64> = conexao
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'mudanca'",
            [],
            |linha| linha.get(0),
        )
        .optional()?;
    Ok(numero.unwrap_or(0))
}

fn itens_que_mudaram(novo: &Connection, atual: &Path) -> Result<Vec<ItemId>, Erro> {
    let ler = |conexao: &Connection| -> Result<Vec<(ItemId, Impressao, String)>, Erro> {
        let itens = conexao
            .prepare(
                "SELECT item.id, item.impressao, texto.conteudo
                 FROM item JOIN texto ON texto.item = item.ordem ORDER BY item.id",
            )?
            .query_map([], |linha| {
                Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(itens)
    };
    let antes = ler(&Connection::open(atual)?)?;
    let mut mudaram = ler(novo)?;
    mudaram.retain(|depois| {
        antes
            .binary_search_by_key(&depois.0, |(item, ..)| *item)
            .is_ok_and(|posicao| antes[posicao] != *depois)
    });
    Ok(mudaram.into_iter().map(|(item, ..)| item).collect())
}

pub(crate) fn melhor_volta(pasta: &Path) -> Result<Volta, Erro> {
    let mut vazia = None;
    for caminho in copias_da_mais_nova(pasta)? {
        exigir_leitura(&caminho)?;
        let conferida =
            conferir_copia(&caminho).and_then(|conexao| Ok((tem_conteudo(&conexao)?, conexao)));
        match conferida {
            Ok((true, conexao)) => return descrever(caminho, &conexao).map(Volta::Copia),
            Ok((false, _)) => {
                vazia.get_or_insert(caminho);
            }
            Err(_) => {}
        }
    }
    Ok(vazia.map_or(Volta::BancoNovo, Volta::CopiaVazia))
}

pub(crate) fn copia_de_antes_do_recomeco(
    pasta: &Path,
    conexao: &Connection,
) -> Result<Option<CopiaDoBanco>, Erro> {
    if tem_conteudo(conexao)? {
        Ok(None)
    } else {
        copia_de_outra(pasta, conexao)
    }
}

fn copia_de_outra(pasta: &Path, conexao: &Connection) -> Result<Option<CopiaDoBanco>, Erro> {
    let atual = identidade_se_houver(conexao)?;
    let e_de_outra = |copia: &PathBuf| -> Result<bool, Erro> {
        let conexao = abrir_copia(copia)?;
        Ok(identidade_se_houver(&conexao)? != atual && tem_conteudo(&conexao)?)
    };
    copias_da_mais_nova(pasta)?
        .into_iter()
        .filter(|copia| e_de_outra(copia).unwrap_or(false))
        .find_map(|copia| {
            let conexao = conferir_copia(&copia).ok()?;
            Some(descrever(copia, &conexao))
        })
        .transpose()
}

impl Leitor {
    pub fn copia_de_outra_biblioteca(&self) -> Result<Option<CopiaDoBanco>, Erro> {
        copia_de_outra(self.pasta(), &self.conexao)
    }
}

fn ultima_com_conteudo(copias: &[PathBuf]) -> Option<PathBuf> {
    let cheia = |copia: &&PathBuf| abrir_copia(copia).and_then(|conexao| tem_conteudo(&conexao));
    let achada = copias
        .iter()
        .rev()
        .find(|copia| cheia(copia).unwrap_or(false));
    achada.cloned()
}

fn descrever(caminho: PathBuf, conexao: &Connection) -> Result<CopiaDoBanco, Erro> {
    let feita_em = fs::metadata(&caminho)
        .and_then(|dados| dados.modified())
        .map_err(Erro::arquivo(&caminho))?;
    let itens = conexao.query_row(
        "SELECT count(*) FROM item WHERE lixeira_em IS NULL",
        [],
        |linha| linha.get(0),
    )?;
    Ok(CopiaDoBanco {
        caminho,
        feita_em: em_milissegundos(feita_em),
        itens,
    })
}

fn identidade_se_houver(conexao: &Connection) -> Result<Option<BibliotecaId>, Erro> {
    if conexao.table_exists(Some("main"), "biblioteca")? {
        identidade(conexao).map(Some)
    } else {
        Ok(None)
    }
}

fn tem_conteudo(conexao: &Connection) -> Result<bool, Erro> {
    for tabela in TABELAS_COM_CONTEUDO {
        if !conexao.table_exists(Some("main"), tabela)? {
            continue;
        }
        let pergunta = format!("SELECT EXISTS (SELECT 1 FROM {tabela})");
        if conexao.query_row(&pergunta, [], |linha| linha.get(0))? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn voltar_a(pasta: &Path, copia: &Path) -> Result<(), Erro> {
    trocar_banco(pasta, &conferir_copia(copia)?)
}

fn copias_da_mais_nova(pasta: &Path) -> Result<Vec<PathBuf>, Erro> {
    let mut copias: Vec<_> = copias_que_comecam(&caminho_das_copias(pasta), "")?
        .into_iter()
        .filter_map(|copia| {
            let quando = fs::metadata(&copia)
                .and_then(|dados| dados.modified())
                .ok()?;
            Some((quando, copia))
        })
        .collect();
    copias.sort();
    Ok(copias.into_iter().rev().map(|(_, copia)| copia).collect())
}

fn conferir_copia(banco: &Path) -> Result<Connection, Erro> {
    let ilegivel = || Erro::CopiaIlegivel {
        caminho: banco.to_path_buf(),
    };
    let conexao = abrir_copia(banco).map_err(|_| ilegivel())?;
    let resposta: String = conexao
        .query_row("PRAGMA integrity_check(1)", [], |linha| linha.get(0))
        .map_err(|_| ilegivel())?;
    let formato = migration::conferir(&conexao)?;
    if resposta == "ok" && formato.atual > 0 {
        Ok(conexao)
    } else {
        Err(ilegivel())
    }
}

fn abrir_copia(banco: &Path) -> Result<Connection, Erro> {
    let conexao = abrir_e_provar(&banco.to_string_lossy(), OpenFlags::empty())
        .or_else(|erro| abrir_sem_diario(banco).ok_or(erro)?)?;
    ensinar_funcoes(&conexao)?;
    Ok(conexao)
}

fn abrir_sem_diario(banco: &Path) -> Option<rusqlite::Result<Connection>> {
    let diario = fs::metadata(com_final(banco, "-wal")).map_or(0, |dados| dados.len());
    (diario == 0).then(|| {
        let escapado = banco
            .to_string_lossy()
            .replace('%', "%25")
            .replace('?', "%3f")
            .replace('#', "%23");
        abrir_e_provar(
            &format!("file:{escapado}?immutable=1"),
            OpenFlags::SQLITE_OPEN_URI,
        )
    })
}

fn abrir_e_provar(endereco: &str, outras: OpenFlags) -> rusqlite::Result<Connection> {
    let conexao = Connection::open_with_flags(endereco, OpenFlags::SQLITE_OPEN_READ_ONLY | outras)?;
    conexao.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
    Ok(conexao)
}

fn copias_que_comecam(copias: &Path, prefixo: &str) -> Result<Vec<PathBuf>, Erro> {
    let entradas = match fs::read_dir(copias) {
        Err(causa) if causa.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entradas => entradas.map_err(Erro::arquivo(copias))?,
    };
    Ok(entradas
        .filter_map(Result::ok)
        .filter(|entrada| {
            let nome = entrada.file_name();
            let nome = nome.to_string_lossy();
            nome.starts_with(prefixo)
                && nome.ends_with(".db")
                && !nome.starts_with(PREFIXO_DO_DANIFICADO)
        })
        .map(|entrada| entrada.path())
        .collect())
}

fn conteudos(conexao: &Connection) -> Result<Vec<ConteudoGuardado>, Erro> {
    let mut consulta = conexao.prepare("SELECT impressao, extensao, bytes FROM conteudo")?;
    let conteudos = consulta
        .query_map([], |linha| {
            Ok(ConteudoGuardado {
                impressao: linha.get(0)?,
                extensao: linha.get(1)?,
                bytes: linha.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(conteudos)
}

enum Copia {
    Feita(u64),
    Alterada,
    JaEstava,
    Falta,
}

fn copiar_originais(
    de: &Path,
    para: &Path,
    conteudos: &[ConteudoGuardado],
    efeito: Efeito,
    progresso: Progresso<'_>,
) -> Result<Copiado, Erro> {
    if efeito == Efeito::Gravar {
        let entrada = original::pasta_de_entrada(para);
        fs::create_dir_all(&entrada).map_err(Erro::arquivo(&entrada))?;
    }
    let respostas = em_paralelo(conteudos, progresso, |conteudo| {
        copiar_original(de, para, conteudo, efeito)
    });
    let mut copiado = Copiado::default();
    for resposta in respostas {
        match resposta? {
            Copia::Feita(bytes) => {
                copiado.originais += 1;
                copiado.bytes += bytes;
            }
            Copia::Alterada => copiado.alterados += 1,
            Copia::Falta => copiado.faltando += 1,
            Copia::JaEstava => {}
        }
    }
    Ok(copiado)
}

fn copiar_original(
    de: &Path,
    para: &Path,
    conteudo: &ConteudoGuardado,
    efeito: Efeito,
) -> Result<Copia, Erro> {
    let origem = conteudo.em(de);
    for _ in 0..TENTATIVAS_DE_COPIA {
        match tentar_copiar(de, para, conteudo, efeito) {
            Err(Erro::Arquivo { caminho, causa })
                if causa.kind() == io::ErrorKind::NotFound && caminho == origem => {}
            copiado => return copiado,
        }
    }
    Ok(Copia::Falta)
}

fn tentar_copiar(
    de: &Path,
    para: &Path,
    conteudo: &ConteudoGuardado,
    efeito: Efeito,
) -> Result<Copia, Erro> {
    let (origem, destino) = (conteudo.em(de), conteudo.em(para));
    if conteudo.inteiro_em(para) {
        return Ok(Copia::JaEstava);
    }
    let Ok(dados) = fs::metadata(&origem) else {
        return Ok(Copia::Falta);
    };
    if efeito == Efeito::Simular {
        return Ok(Copia::Feita(dados.len()));
    }
    disk_space::exigir_para_copia(para, &origem)?;
    let provisorio = original::pasta_de_entrada(para).join(ItemId::novo().to_string());
    original::duplicar(&origem, &provisorio)?;
    let certo = original::inteiro(&provisorio, conteudo.impressao, conteudo.bytes);
    if destino.exists() {
        if !certo {
            fs::remove_file(&provisorio).map_err(Erro::arquivo(&provisorio))?;
            return Ok(Copia::Alterada);
        }
        original::separar_alterado(para, &destino)?;
    }
    original::colocar(&provisorio, &destino)?;
    Ok(if certo {
        Copia::Feita(conteudo.bytes)
    } else {
        Copia::Alterada
    })
}

fn copiar_miniaturas(de: &Path, para: &Path) -> Result<(), Erro> {
    let miniaturas = Connection::open(caminho_das_miniaturas(de))?;
    match copiar_banco(&miniaturas, &caminho_das_miniaturas(para)) {
        Err(Erro::Banco(causa)) if esta_danificado(&causa) => Ok(()),
        copiadas => copiadas,
    }
}

fn copiar_dados_dos_apps(de: &Path, para: &Path) -> Result<(), Erro> {
    if !de.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(para).map_err(Erro::arquivo(para))?;
    for entrada in fs::read_dir(de).map_err(Erro::arquivo(de))? {
        let entrada = entrada.map_err(Erro::arquivo(de))?;
        let (origem, destino) = (entrada.path(), para.join(entrada.file_name()));
        let tipo = entrada.file_type().map_err(Erro::arquivo(&origem))?;
        if tipo.is_dir() {
            copiar_dados_dos_apps(&origem, &destino)?;
        } else if tipo.is_file() {
            copiar_dado(&origem, &destino)?;
        }
    }
    Ok(())
}

fn copiar_dado(origem: &Path, destino: &Path) -> Result<(), Erro> {
    let nome = origem.to_string_lossy();
    if ["-wal", "-shm", ".lock"]
        .iter()
        .any(|anexo| nome.ends_with(anexo))
    {
        return Ok(());
    }
    if nome.ends_with(".db") {
        let conexao = Connection::open_with_flags(origem, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        match copiar_banco(&conexao, destino) {
            Err(Erro::Banco(causa)) if esta_danificado(&causa) => {}
            copiado => return copiado,
        }
    }
    fs::copy(origem, destino)
        .map(drop)
        .map_err(Erro::arquivo(origem))
}

struct DadosTrocados(Vec<(PathBuf, PathBuf)>);

impl DadosTrocados {
    fn voltar(self) -> Result<(), Erro> {
        for (guardado, lugar) in self.0.into_iter().rev() {
            if lugar.exists() {
                fs::remove_dir_all(&lugar).map_err(Erro::arquivo(&lugar))?;
            }
            if guardado.exists() {
                fs::rename(&guardado, &lugar).map_err(Erro::arquivo(&lugar))?;
            }
        }
        Ok(())
    }
}

fn trocar_dados_dos_apps(copia: &Path, pasta: &Path) -> Result<DadosTrocados, Erro> {
    let (novos, apps) = (pasta.join("apps.novo"), pasta.join(PASTA_DOS_APPS));
    if novos.exists() {
        fs::remove_dir_all(&novos).map_err(Erro::arquivo(&novos))?;
    }
    let mut trocados = DadosTrocados(Vec::new());
    copiar_dados_dos_apps(&copia.join(PASTA_DOS_APPS), &novos)?;
    if !novos.is_dir() {
        return Ok(trocados);
    }
    let guardados = pasta_das_copias(pasta)?.join(format!("apps-antes-de-voltar-{}", agora()));
    for caminho in [&apps, &guardados] {
        fs::create_dir_all(caminho).map_err(Erro::arquivo(caminho))?;
    }
    for novo in fs::read_dir(&novos).map_err(Erro::arquivo(&novos))? {
        let novo = novo.map_err(Erro::arquivo(&novos))?;
        let (lugar, guardado) = (
            apps.join(novo.file_name()),
            guardados.join(novo.file_name()),
        );
        if let Err(erro) = trocar_pasta(&novo.path(), &lugar, &guardado) {
            trocados.voltar()?;
            return Err(erro);
        }
        trocados.0.push((guardado, lugar));
    }
    fs::remove_dir_all(&novos).map_err(Erro::arquivo(&novos))?;
    Ok(trocados)
}

fn trocar_pasta(nova: &Path, lugar: &Path, guardado: &Path) -> Result<(), Erro> {
    if lugar.exists() {
        fs::rename(lugar, guardado).map_err(Erro::arquivo(lugar))?;
    }
    fs::rename(nova, lugar).map_err(|causa| {
        let _devolvida = fs::rename(guardado, lugar);
        Erro::arquivo(lugar)(causa)
    })
}

fn exigir_destino_livre(dentro: &Path, destino: &Path) -> Result<(), Erro> {
    let ja_existe = destino.ancestors().find(|acima| acima.exists());
    if real(ja_existe.unwrap_or(Path::new(".")))?.starts_with(dentro) {
        return Err(Erro::CopiaDentroDaBiblioteca);
    }
    let comecada = destino.join(BANCO_INCOMPLETO).is_file();
    let ocupada = destino.exists()
        && fs::read_dir(destino)
            .map_err(Erro::arquivo(destino))?
            .next()
            .is_some();
    if ocupada && !comecada {
        Err(Erro::PastaOcupada {
            caminho: destino.to_path_buf(),
        })
    } else {
        Ok(())
    }
}

fn real(caminho: &Path) -> Result<PathBuf, Erro> {
    fs::canonicalize(caminho).map_err(Erro::arquivo(caminho))
}
