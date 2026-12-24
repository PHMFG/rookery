use rookery_store::{Consulta, Erro, Lugar, Pasta, Regra};

use crate::filter::{Chave, Entendido};
use crate::split::{Pedaco, cortar};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Escrito {
    pub filtros: Vec<Filtro>,
    pub palavras: Vec<Regra>,
    pub frase: String,
    pub lugar: Lugar,
    pub avisos: Vec<Aviso>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filtro {
    pub escrito: String,
    pub regras: Vec<Regra>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub escrito: String,
    pub dica: &'static str,
}

impl Escrito {
    pub fn so_filtros(&self) -> Consulta {
        Consulta {
            regras: self
                .filtros
                .iter()
                .flat_map(|filtro| filtro.regras.iter().cloned())
                .collect(),
            lugar: self.lugar,
            ..Consulta::default()
        }
    }

    pub fn com_palavras(&self) -> Consulta {
        let mut consulta = self.so_filtros();
        consulta.regras.extend(self.palavras.iter().cloned());
        consulta
    }
}

pub fn ler(escrito: &str, pastas: &[Pasta]) -> Result<Escrito, Erro> {
    let mut lido = Escrito::default();
    for pedaco in cortar(escrito) {
        match pedaco.chave.as_deref().and_then(Chave::do_nome) {
            Some(chave) => lido.filtrar(pedaco, chave, pastas)?,
            None => lido.procurar(pedaco),
        }
    }
    Ok(lido)
}

impl Escrito {
    fn filtrar(&mut self, pedaco: Pedaco, chave: Chave, pastas: &[Pasta]) -> Result<(), Erro> {
        match chave.entender(&pedaco.valor, pastas)? {
            Entendido::Regras(regras) if pedaco.negado => self.filtros.push(Filtro {
                escrito: pedaco.escrito,
                regras: vec![negar(regras)],
            }),
            Entendido::Regras(regras) => self.filtros.push(Filtro {
                escrito: pedaco.escrito,
                regras,
            }),
            Entendido::Lugar(lugar) => {
                if !pedaco.negado {
                    self.lugar = lugar;
                }
            }
            Entendido::Nao(dica) => self.avisos.push(Aviso {
                escrito: pedaco.escrito,
                dica,
            }),
        }
        Ok(())
    }

    fn procurar(&mut self, pedaco: Pedaco) {
        let texto = match pedaco.chave {
            Some(chave) => format!("{chave}:{}", pedaco.valor),
            None => pedaco.valor,
        };
        let regra = if pedaco.entre_aspas {
            Regra::Frase(texto.clone())
        } else {
            Regra::Texto(texto.clone())
        };
        if pedaco.negado {
            self.filtros.push(Filtro {
                escrito: pedaco.escrito,
                regras: vec![negar(vec![regra])],
            });
            return;
        }
        self.palavras.push(regra);
        if !self.frase.is_empty() {
            self.frase.push(' ');
        }
        self.frase.push_str(&texto);
    }
}

fn negar(mut regras: Vec<Regra>) -> Regra {
    match (regras.pop(), regras.pop()) {
        (Some(unica), None) => Regra::Nao(Box::new(unica)),
        (fim, inicio) => Regra::Nao(Box::new(Regra::Todas(
            inicio.into_iter().chain(fim).collect(),
        ))),
    }
}
