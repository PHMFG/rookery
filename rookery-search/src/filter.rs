use rookery_store::{Error, Folder, FolderId, Period, Place, Rating, Rule, fold_text};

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
    Regras(Vec<Rule>),
    Lugar(Place),
    Nao(&'static str),
}

impl Chave {
    pub(crate) fn do_nome(nome: &str) -> Option<Self> {
        let nome = fold_text(nome);
        CHAVES
            .iter()
            .find(|(_, nomes)| nomes.contains(&nome.as_str()))
            .map(|(chave, _)| *chave)
    }

    pub(crate) fn entender(self, valor: &str, pastas: &[Folder]) -> Result<Entendido, Error> {
        let simples = fold_text(valor);
        let regra = match self {
            Self::Tipo => tipo(&simples).map(Rule::FileKind),
            Self::Formato => (!simples.is_empty()).then_some(Rule::Format(simples)),
            Self::Etiqueta => {
                (!simples.is_empty()).then(|| Rule::TagIgnoringAccents(valor.to_owned()))
            }
            Self::Pasta => achar_pasta(&simples, pastas).map(Rule::Folder),
            Self::Cor => cor(&simples).map(Rule::NearColor),
            Self::Avaliacao => simples
                .parse()
                .ok()
                .and_then(Rating::new)
                .map(Rule::MinRating),
            Self::Maior => bytes(&simples).map(Rule::BytesAtLeast),
            Self::Menor => bytes(&simples).map(Rule::BytesAtMost),
            Self::Desde => Period::parse(&simples)?.map(|dia| Rule::AddedSince(dia.start)),
            Self::Ate => Period::parse(&simples)?.map(|dia| Rule::AddedUntil(dia.end)),
            Self::Dia => {
                return Ok(
                    Period::parse(&simples)?.map_or(Entendido::Nao(self.dica()), |dia| {
                        Entendido::Regras(vec![
                            Rule::AddedSince(dia.start),
                            Rule::AddedUntil(dia.end),
                        ])
                    }),
                );
            }
            Self::Sem => match simples.as_str() {
                "etiqueta" | "etiquetas" | "tag" | "tags" => Some(Rule::Untagged),
                "pasta" | "pastas" | "folder" | "folders" => Some(Rule::Unfiled),
                _ => None,
            },
            Self::Em => {
                return Ok(match simples.as_str() {
                    "lixeira" | "trash" => Entendido::Lugar(Place::Trash),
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

fn achar_pasta(escrita: &str, pastas: &[Folder]) -> Option<FolderId> {
    let escrita = escrita.trim();
    pastas
        .iter()
        .filter(|pasta| fica_em(pasta, escrita, pastas, pastas.len()))
        .min_by_key(|pasta| fold_text(&pasta.name) != escrita)
        .map(|pasta| pasta.id)
}

fn fica_em(pasta: &Folder, escrita: &str, pastas: &[Folder], andares: usize) -> bool {
    let nome = fold_text(&pasta.name);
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
            .find(|outra| Some(outra.id) == pasta.parent)
            .is_some_and(|mae| fica_em(mae, acima.trim(), pastas, andares - 1))
}
