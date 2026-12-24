use rookery_indexer::{Achado, Cliente, Conteudo, Erro, Falha, Identidade, Novo, Onde};
use rookery_store::ItemId;

use crate::{Falta, Indice, Leitura, ParaLer, Semelhante};

impl Indice for Cliente {
    fn procurar(
        &self,
        frase: &str,
        quantos: usize,
        entre: Option<&[ItemId]>,
    ) -> Result<Vec<Semelhante>, Falta> {
        let onde = entre.map_or(Onde::EmTudo, |itens| Onde::Entre(identidades(itens)));
        Ok(semelhantes(&self.pesquisar(frase, quantos, onde)?))
    }

    fn parecidos(&self, com: &ParaLer, quantos: usize) -> Result<Vec<Semelhante>, Falta> {
        let vetor = match self.vetor_guardado(identidade(com.item))? {
            Some(vetor) => vetor,
            None => self.vetor_do_conteudo(conteudo(&com.leitura))?,
        };
        Ok(semelhantes(&self.proximos(vetor, quantos, Onde::EmTudo)?))
    }

    fn faltam(&self, itens: &[ItemId]) -> Result<Vec<ItemId>, Falta> {
        let faltam = Self::faltam(self, &identidades(itens))?;
        Ok(faltam.into_iter().map(item).collect())
    }

    fn guardar(&self, novos: &[ParaLer]) -> Result<(), Falta> {
        let novos: Vec<Novo> = novos
            .iter()
            .map(|novo| Novo {
                item: identidade(novo.item),
                conteudo: conteudo(&novo.leitura),
            })
            .collect();
        Ok(self.indexar(&novos)?)
    }

    fn esquecer(&self, itens: &[ItemId]) -> Result<(), Falta> {
        Ok(Self::esquecer(self, &identidades(itens))?)
    }

    fn esquecer_descricao(&self, itens: &[ItemId]) -> Result<(), Falta> {
        Ok(Self::esquecer_descricao(self, &identidades(itens))?)
    }
}

impl From<Erro> for Falta {
    fn from(erro: Erro) -> Self {
        match erro {
            Erro::Programa(Falha::SemModelo) => Self::SemModelo,
            erro => Self::Parado(erro.to_string()),
        }
    }
}

fn identidades(itens: &[ItemId]) -> Vec<Identidade> {
    itens.iter().copied().map(identidade).collect()
}

fn identidade(item: ItemId) -> Identidade {
    Identidade::from(item.bytes())
}

fn item(identidade: Identidade) -> ItemId {
    ItemId::from_bytes(identidade.bytes())
}

fn semelhantes(achados: &[Achado]) -> Vec<Semelhante> {
    achados
        .iter()
        .map(|achado| Semelhante {
            item: item(achado.item),
            semelhanca: achado.semelhanca,
        })
        .collect()
}

fn conteudo(leitura: &Leitura) -> Conteudo {
    match leitura {
        Leitura::Imagem(caminho) => Conteudo::Imagem(caminho.clone()),
        Leitura::Texto {
            titulo,
            texto,
            arquivo,
        } => {
            let titulo = Some(titulo.clone()).filter(|titulo| !titulo.is_empty());
            let texto = texto.clone();
            match arquivo.clone() {
                Some(arquivo) => Conteudo::Documento {
                    titulo,
                    texto,
                    arquivo,
                },
                None => Conteudo::Texto { titulo, texto },
            }
        }
    }
}
