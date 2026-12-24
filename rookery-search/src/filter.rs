use rookery_store::{Avaliacao, Erro, Lugar, Pasta, PastaId, Periodo, Regra, simplificar};

use crate::vocabulary::{bytes, cor, tipo};

const SEPARA_PASTAS: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Chave {
    Tipo,
    Formato,
    Etiqueta,
    Pasta,
    Cor,
    Avaliacao,
    Maior,
    Menor,
    Desde,
    Ate,
    Dia,
    Sem,
    Em,
}

const CHAVES: [(Chave, &[&str]); 13] = [
    (Chave::Tipo, &["tipo", "type"]),
    (Chave::Formato, &["formato", "format", "ext"]),
    (Chave::Etiqueta, &["tag", "etiqueta"]),
    (Chave::Pasta, &["pasta", "folder"]),
    (Chave::Cor, &["cor", "color"]),
    (
        Chave::Avaliacao,
        &["avaliacao", "estrelas", "rating", "stars"],
    ),
    (Chave::Maior, &["maior", "larger"]),
    (Chave::Menor, &["menor", "smaller"]),
    (Chave::Desde, &["desde", "since"]),
    (Chave::Ate, &["ate", "until"]),
    (Chave::Dia, &["dia", "data", "date"]),
    (Chave::Sem, &["sem", "without"]),
    (Chave::Em, &["em", "in"]),
];

pub(crate) enum Entendido {
    Regras(Vec<Regra>),
    Lugar(Lugar),
    Nao(&'static str),
}

impl Chave {
    pub(crate) fn do_nome(nome: &str) -> Option<Self> {
        let nome = simplificar(nome);
        CHAVES
            .iter()
            .find(|(_, nomes)| nomes.contains(&nome.as_str()))
            .map(|(chave, _)| *chave)
    }

    pub(crate) fn entender(self, valor: &str, pastas: &[Pasta]) -> Result<Entendido, Erro> {
        let simples = simplificar(valor);
        let regra = match self {
            Self::Tipo => tipo(&simples).map(Regra::Tipo),
            Self::Formato => (!simples.is_empty()).then_some(Regra::Formato(simples)),
            Self::Etiqueta => {
                (!simples.is_empty()).then(|| Regra::EtiquetaSemAcento(valor.to_owned()))
            }
            Self::Pasta => achar_pasta(&simples, pastas).map(Regra::Pasta),
            Self::Cor => cor(&simples).map(Regra::PertoDaCor),
            Self::Avaliacao => simples
                .parse()
                .ok()
                .and_then(Avaliacao::nova)
                .map(Regra::AvaliacaoMinima),
            Self::Maior => bytes(&simples).map(Regra::BytesDesde),
            Self::Menor => bytes(&simples).map(Regra::BytesAte),
            Self::Desde => Periodo::ler(&simples)?.map(|dia| Regra::GuardadoDesde(dia.inicio)),
            Self::Ate => Periodo::ler(&simples)?.map(|dia| Regra::GuardadoAte(dia.fim)),
            Self::Dia => {
                return Ok(
                    Periodo::ler(&simples)?.map_or(Entendido::Nao(self.dica()), |dia| {
                        Entendido::Regras(vec![
                            Regra::GuardadoDesde(dia.inicio),
                            Regra::GuardadoAte(dia.fim),
                        ])
                    }),
                );
            }
            Self::Sem => match simples.as_str() {
                "etiqueta" | "etiquetas" | "tag" | "tags" => Some(Regra::SemEtiqueta),
                "pasta" | "pastas" | "folder" | "folders" => Some(Regra::SemPasta),
                _ => None,
            },
            Self::Em => {
                return Ok(match simples.as_str() {
                    "lixeira" | "trash" => Entendido::Lugar(Lugar::Lixeira),
                    _ => Entendido::Nao(self.dica()),
                });
            }
        };
        Ok(regra.map_or(Entendido::Nao(self.dica()), |regra| {
            Entendido::Regras(vec![regra])
        }))
    }

    const fn dica(self) -> &'static str {
        match self {
            Self::Tipo => "use imagem, vídeo, áudio, fonte, 3d, documento ou outro",
            Self::Formato => "escreva a extensão, como formato:png",
            Self::Etiqueta => "escreva a etiqueta, como tag:rua",
            Self::Pasta => "essa pasta não existe na biblioteca",
            Self::Cor => "use o nome de uma cor ou um código, como cor:azul ou cor:#3366ff",
            Self::Avaliacao => "use um número de 1 a 5",
            Self::Maior | Self::Menor => "escreva um tamanho, como 2mb",
            Self::Desde | Self::Ate | Self::Dia => "use hoje, ontem, 2026, 2026-12 ou 2026-12-22",
            Self::Sem => "use sem:etiqueta ou sem:pasta",
            Self::Em => "use em:lixeira",
        }
    }
}

fn achar_pasta(escrita: &str, pastas: &[Pasta]) -> Option<PastaId> {
    let escrita = escrita.trim();
    pastas
        .iter()
        .filter(|pasta| fica_em(pasta, escrita, pastas, pastas.len()))
        .min_by_key(|pasta| simplificar(&pasta.nome) != escrita)
        .map(|pasta| pasta.id)
}

fn fica_em(pasta: &Pasta, escrita: &str, pastas: &[Pasta], andares: usize) -> bool {
    let nome = simplificar(&pasta.nome);
    if nome == escrita {
        return !nome.is_empty();
    }
    let Some(acima) = escrita
        .strip_suffix(nome.as_str())
        .map(str::trim_end)
        .and_then(|acima| acima.strip_suffix(SEPARA_PASTAS))
    else {
        return false;
    };
    andares > 0
        && pastas
            .iter()
            .find(|outra| Some(outra.id) == pasta.mae)
            .is_some_and(|mae| fica_em(mae, acima.trim(), pastas, andares - 1))
}
