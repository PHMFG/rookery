use std::collections::HashSet;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::protocol::Parte;
use crate::queue::{Fila, Pendente};
use crate::store::{Armazem, Lugar, Resumo, Vetores};
use crate::vector_index::Peneira;
use crate::{Achado, Conteudo, Falha, Identidade, Novo, Onde, Situacao, Vetor};

pub(crate) struct Acervo {
    armazem: Box<dyn Armazem>,
    peneira: Peneira,
    fila: Fila,
}

impl Acervo {
    pub fn abrir(biblioteca: &Path) -> Result<Self, Falha> {
        Self::com_armazem(
            Box::new(Vetores::abrir(biblioteca)?),
            Fila::abrir(biblioteca)?,
        )
    }

    fn com_armazem(armazem: Box<dyn Armazem>, fila: Fila) -> Result<Self, Falha> {
        Ok(Self {
            peneira: Peneira::carregar(armazem.as_ref())?,
            armazem,
            fila,
        })
    }

    pub fn proximos(
        &self,
        vetor: &Vetor,
        quantos: usize,
        onde: &Onde,
    ) -> Result<Vec<Achado>, Falha> {
        let candidatos = self.peneira.candidatos(vetor, quantos, onde);
        let mut achados = Vec::with_capacity(candidatos.len());
        for lugar in candidatos {
            if let Some(guardado) = self.armazem.ler(lugar)? {
                achados.push(Achado {
                    item: lugar.item,
                    semelhanca: vetor.semelhanca(&guardado),
                });
            }
        }
        achados.sort_unstable_by(|a, b| {
            b.semelhanca
                .total_cmp(&a.semelhanca)
                .then(a.item.cmp(&b.item))
        });
        let mut vistos = HashSet::new();
        achados.retain(|achado| vistos.insert(achado.item));
        achados.truncate(quantos);
        Ok(achados)
    }

    pub fn vetor_de(&self, item: Identidade) -> Result<Option<Vetor>, Falha> {
        for parte in Parte::TODAS {
            if let Some(vetor) = self.armazem.ler(Lugar { item, parte })? {
                return Ok(Some(vetor));
            }
        }
        Ok(None)
    }

    pub fn enfileirar(&mut self, novos: &[Novo]) -> Result<(), Falha> {
        let mut mudaram = Vec::with_capacity(novos.len());
        for novo in novos {
            let lugar = lugar_de(novo.item, &novo.conteudo);
            if self.armazem.resumo(lugar)? == Some(resumir(&novo.conteudo)?) {
                self.fila.esquecer(&[lugar])?;
            } else {
                mudaram.push(novo.clone());
            }
        }
        self.fila.entrar(&mudaram)
    }

    pub fn esquecer(&mut self, itens: &[Identidade]) -> Result<(), Falha> {
        let lugares: Vec<Lugar> = itens
            .iter()
            .flat_map(|item| Parte::TODAS.map(|parte| Lugar { item: *item, parte }))
            .collect();
        self.tirar(&lugares)
    }

    pub fn esquecer_descricao(&mut self, itens: &[Identidade]) -> Result<(), Falha> {
        let lugares: Vec<Lugar> = itens
            .iter()
            .map(|item| Lugar {
                item: *item,
                parte: Parte::Descricao,
            })
            .collect();
        self.tirar(&lugares)
    }

    fn tirar(&mut self, lugares: &[Lugar]) -> Result<(), Falha> {
        self.fila.esquecer(lugares)?;
        self.armazem.apagar(lugares)?;
        self.peneira.tirar(lugares);
        Ok(())
    }

    pub fn faltam(&self, itens: Vec<Identidade>) -> Result<Vec<Identidade>, Falha> {
        let prontos = self.peneira.itens();
        let mut faltam = Vec::new();
        for item in itens {
            if !prontos.contains(&item) && !self.fila.conhece(item)? {
                faltam.push(item);
            }
        }
        Ok(faltam)
    }

    pub fn situacao(&self) -> Result<Situacao, Falha> {
        Ok(Situacao {
            prontos: self.peneira.tamanho(),
            na_fila: self.fila.tamanho()?,
            danificados: self.fila.danificados()?,
        })
    }

    pub fn proximo_da_fila(&mut self) -> Result<Option<Pendente>, Falha> {
        self.fila.proximo()
    }

    pub fn concluir(&mut self, pendente: &Pendente, vetor: &Vetor) -> Result<(), Falha> {
        if self.fila.ainda_espera(pendente)? {
            let lugar = lugar_de(pendente.item, &pendente.conteudo);
            let resumo = resumir(&pendente.conteudo)?;
            self.armazem.gravar(lugar, resumo, vetor)?;
            self.peneira.por(lugar, vetor);
        }
        self.fila.concluir(pendente)
    }

    pub fn recusar(&mut self, pendente: &Pendente, motivo: &str) -> Result<(), Falha> {
        self.fila.recusar(pendente, motivo)
    }

    pub fn devolver(&mut self, pendente: &Pendente) -> Result<(), Falha> {
        self.fila.devolver(pendente)
    }

    pub fn soltar(&mut self, pendente: &Pendente) {
        self.fila.soltar(pendente);
    }
}

const fn lugar_de(item: Identidade, conteudo: &Conteudo) -> Lugar {
    Lugar {
        item,
        parte: conteudo.parte(),
    }
}

fn resumir(conteudo: &Conteudo) -> Result<Resumo, Falha> {
    let escrito = serde_json::to_vec(conteudo).map_err(|causa| Falha::Pedido(causa.to_string()))?;
    Ok(Sha256::digest(escrito).into())
}

#[cfg(test)]
mod testes {
    use std::collections::BTreeMap;

    use super::*;
    use crate::vector::NUMEROS;

    #[derive(Default)]
    struct NaMemoria(BTreeMap<Lugar, (Resumo, Vetor)>);

    impl Armazem for NaMemoria {
        fn ler_todos(&self, receber: &mut dyn FnMut(Lugar, Vetor)) -> Result<(), Falha> {
            self.0
                .iter()
                .for_each(|(lugar, (_, vetor))| receber(*lugar, vetor.clone()));
            Ok(())
        }

        fn ler(&self, lugar: Lugar) -> Result<Option<Vetor>, Falha> {
            Ok(self.0.get(&lugar).map(|(_, vetor)| vetor.clone()))
        }

        fn resumo(&self, lugar: Lugar) -> Result<Option<Resumo>, Falha> {
            Ok(self.0.get(&lugar).map(|(resumo, _)| *resumo))
        }

        fn gravar(&mut self, lugar: Lugar, resumo: Resumo, vetor: &Vetor) -> Result<(), Falha> {
            self.0.insert(lugar, (resumo, vetor.clone()));
            Ok(())
        }

        fn apagar(&mut self, lugares: &[Lugar]) -> Result<(), Falha> {
            self.0.retain(|lugar, _| !lugares.contains(lugar));
            Ok(())
        }
    }

    fn sorteado(semente: u32) -> Vetor {
        let mut estado = u64::from(semente).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let numeros: Vec<f32> = (0..NUMEROS)
            .map(|_| {
                estado ^= estado << 13;
                estado ^= estado >> 7;
                estado ^= estado << 17;
                (estado >> 40) as f32 / (1_u32 << 23) as f32 - 1.0
            })
            .collect();
        Vetor::novo(&numeros).expect("números sorteados formam um vetor")
    }

    fn item(numero: u32) -> Identidade {
        Identidade::from(u128::from(numero).to_be_bytes())
    }

    fn aparencia(numero: u32) -> Lugar {
        Lugar {
            item: item(numero),
            parte: Parte::Aparencia,
        }
    }

    fn acervo(pasta: &Path, quantos: u32) -> Acervo {
        let armazem = NaMemoria(
            (0..quantos)
                .map(|numero| (aparencia(numero), ([0; 32], sorteado(numero + 1))))
                .collect(),
        );
        let fila = Fila::abrir(pasta).expect("a fila de teste abre");
        Acervo::com_armazem(Box::new(armazem), fila).expect("a memória pode ser lida")
    }

    fn texto(numero: u32) -> Novo {
        Novo {
            item: item(numero),
            conteudo: Conteudo::Texto {
                titulo: None,
                texto: "gato".into(),
            },
        }
    }

    #[test]
    fn o_proprio_vetor_vem_primeiro_entre_milhares() {
        let pasta = tempfile::tempdir().unwrap();
        let achados = acervo(pasta.path(), 3000)
            .proximos(&sorteado(1235), 10, &Onde::EmTudo)
            .unwrap();
        assert_eq!(achados.len(), 10);
        assert_eq!(achados[0].item, item(1234));
        assert!((achados[0].semelhanca - 1.0).abs() < 1e-5);
        assert!(achados.is_sorted_by(|a, b| a.semelhanca >= b.semelhanca));
    }

    #[test]
    fn a_ordem_final_usa_os_768_numeros() {
        let pasta = tempfile::tempdir().unwrap();
        let acervo = acervo(pasta.path(), 400);
        let pergunta = sorteado(9999);
        let mut certos: Vec<_> = (0..400)
            .map(|n| (sorteado(n + 1).semelhanca(&pergunta), item(n)))
            .collect();
        certos.sort_unstable_by(|(a, _), (b, _)| b.total_cmp(a));
        let achados = acervo.proximos(&pergunta, 20, &Onde::EmTudo).unwrap();
        assert!(
            achados
                .iter()
                .zip(&certos)
                .all(|(achado, (_, item))| achado.item == *item)
        );
    }

    #[test]
    fn o_filtro_vale_antes_da_escolha_dos_melhores() {
        let pasta = tempfile::tempdir().unwrap();
        let poucos = vec![item(5), item(2900)];
        let mut achados: Vec<_> = acervo(pasta.path(), 3000)
            .proximos(&sorteado(1235), 10, &Onde::Entre(poucos.clone()))
            .unwrap()
            .into_iter()
            .map(|achado| achado.item)
            .collect();
        achados.sort_unstable();
        assert_eq!(achados, poucos);
    }

    #[test]
    fn biblioteca_vazia_responde_vazio() {
        let pasta = tempfile::tempdir().unwrap();
        let achados = acervo(pasta.path(), 0)
            .proximos(&sorteado(1), 10, &Onde::EmTudo)
            .unwrap();
        assert!(achados.is_empty());
    }

    #[test]
    fn item_esquecido_durante_a_leitura_nao_volta() {
        let pasta = tempfile::tempdir().unwrap();
        let mut acervo = acervo(pasta.path(), 0);
        acervo.enfileirar(&[texto(1), texto(2)]).unwrap();
        let em_leitura = acervo.proximo_da_fila().unwrap().unwrap();
        acervo.esquecer(&[em_leitura.item]).unwrap();
        acervo.concluir(&em_leitura, &sorteado(1)).unwrap();
        let situacao = acervo.situacao().unwrap();
        assert_eq!((situacao.prontos, situacao.na_fila), (0, 1));
    }

    #[test]
    fn faltam_so_os_que_ninguem_leu_nem_vai_ler() {
        let pasta = tempfile::tempdir().unwrap();
        let mut acervo = acervo(pasta.path(), 2);
        acervo.enfileirar(&[texto(7), texto(8)]).unwrap();
        let ruim = acervo.proximo_da_fila().unwrap().unwrap();
        acervo.recusar(&ruim, "danificado").unwrap();
        let itens = [0, 1, 7, 8, 9].map(item).to_vec();
        assert_eq!(acervo.faltam(itens).unwrap(), [item(9)]);
    }

    #[test]
    fn item_com_aparencia_e_descricao_aparece_uma_vez_com_a_melhor_nota() {
        let pasta = tempfile::tempdir().unwrap();
        let mut acervo = acervo(pasta.path(), 3);
        acervo.enfileirar(&[texto(0)]).unwrap();
        let descricao = acervo.proximo_da_fila().unwrap().unwrap();
        acervo.concluir(&descricao, &sorteado(77)).unwrap();
        let achados = acervo.proximos(&sorteado(77), 10, &Onde::EmTudo).unwrap();
        assert_eq!(achados.len(), 3);
        assert_eq!(achados[0].item, item(0));
        assert!((achados[0].semelhanca - 1.0).abs() < 1e-5);
        assert_eq!(acervo.situacao().unwrap().prontos, 3);
        acervo.esquecer_descricao(&[item(0)]).unwrap();
        let achados = acervo.proximos(&sorteado(1), 1, &Onde::EmTudo).unwrap();
        assert_eq!(achados[0].item, item(0));
    }

    #[test]
    fn conteudo_igual_ao_ja_lido_nao_volta_para_a_fila() {
        let pasta = tempfile::tempdir().unwrap();
        let mut acervo = acervo(pasta.path(), 0);
        acervo.enfileirar(&[texto(1)]).unwrap();
        let pendente = acervo.proximo_da_fila().unwrap().unwrap();
        acervo.concluir(&pendente, &sorteado(5)).unwrap();
        acervo.enfileirar(&[texto(1)]).unwrap();
        assert_eq!(acervo.situacao().unwrap().na_fila, 0);
        let mudou = Novo {
            conteudo: Conteudo::Texto {
                titulo: None,
                texto: "gato preto".into(),
            },
            ..texto(1)
        };
        acervo.enfileirar(&[mudou]).unwrap();
        assert_eq!(acervo.situacao().unwrap().na_fila, 1);
    }
}
