use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::fila::Pendente;
use crate::imagem::Imagem;
use crate::{Falha, Vetor};

const MAIS_PRONTOS: usize = 2;

pub(crate) enum Leitura {
    Frase(String),
    Texto {
        titulo: Option<String>,
        texto: String,
    },
    Imagem(Imagem),
}

pub(crate) struct Urgente {
    pub leitura: Leitura,
    pub resposta: Sender<Result<Vetor, Falha>>,
}

pub(crate) struct Pronto {
    pub pendente: Pendente,
    pub leitura: Leitura,
    pub trabalho: Trabalho,
}

pub(crate) enum Tarefa {
    Urgente(Urgente),
    Pronto(Pronto),
}

#[derive(PartialEq, Eq)]
enum Entrada {
    Aberta,
    Fechada,
}

#[derive(PartialEq, Eq)]
enum Fundo {
    Andando,
    Parado,
}

struct Estado {
    urgentes: VecDeque<Urgente>,
    prontos: VecDeque<Pronto>,
    fundo: Fundo,
    novidades: u64,
    trabalhos: usize,
    ultimo: Instant,
    porta: Entrada,
}

pub(crate) struct Bancada {
    estado: Mutex<Estado>,
    mudou: Condvar,
}

pub(crate) struct Trabalho(Arc<Bancada>);

impl Bancada {
    pub fn nova() -> Arc<Self> {
        Arc::new(Self {
            estado: Mutex::new(Estado {
                urgentes: VecDeque::new(),
                prontos: VecDeque::new(),
                fundo: Fundo::Andando,
                novidades: 0,
                trabalhos: 0,
                ultimo: Instant::now(),
                porta: Entrada::Aberta,
            }),
            mudou: Condvar::new(),
        })
    }

    pub fn comecar(self: &Arc<Self>) -> Trabalho {
        self.mudar(|estado| estado.trabalhos += 1);
        Trabalho(Arc::clone(self))
    }

    pub fn pedir(&self, leitura: Leitura) -> Receiver<Result<Vetor, Falha>> {
        let (resposta, chegada) = mpsc::channel();
        self.mudar(|estado| estado.urgentes.push_back(Urgente { leitura, resposta }));
        chegada
    }

    pub fn urgente(&self) -> Option<Urgente> {
        self.estado().urgentes.pop_front()
    }

    pub fn tarefa(&self) -> Tarefa {
        let mut estado = self.estado();
        loop {
            if let Some(urgente) = estado.urgentes.pop_front() {
                return Tarefa::Urgente(urgente);
            }
            if let Some(pronto) = estado.prontos.pop_front() {
                self.mudou.notify_all();
                return Tarefa::Pronto(pronto);
            }
            estado = self.esperar(estado);
        }
    }

    pub fn entregar(&self, pronto: Pronto) {
        let mut estado = self.estado();
        while estado.prontos.len() >= MAIS_PRONTOS {
            estado = self.esperar(estado);
        }
        estado.prontos.push_back(pronto);
        self.mudou.notify_all();
    }

    pub fn novidades(&self) -> u64 {
        self.estado().novidades
    }

    pub fn avisar(&self) {
        self.mudar(|estado| estado.novidades += 1);
    }

    pub fn acordar(&self) {
        self.mudar(|estado| {
            estado.novidades += 1;
            estado.fundo = Fundo::Andando;
        });
    }

    pub fn parar_o_fundo(&self) {
        self.mudar(|estado| estado.fundo = Fundo::Parado);
    }

    pub fn esperar_o_fundo(&self) {
        let mut estado = self.estado();
        while estado.fundo == Fundo::Parado {
            estado = self.esperar(estado);
        }
    }

    pub fn esperar_novidade(&self, vistas: u64) {
        let mut estado = self.estado();
        while estado.novidades == vistas {
            estado = self.esperar(estado);
        }
    }

    pub fn fechar(&self) {
        self.mudar(|estado| estado.porta = Entrada::Fechada);
    }

    pub fn esperar_descanso(&self, descanso: Duration) {
        let mut estado = self.estado();
        while estado.porta == Entrada::Aberta {
            let parado = estado.ultimo.elapsed();
            if estado.trabalhos > 0 {
                estado = self.esperar(estado);
            } else if parado < descanso {
                (estado, _) = self
                    .mudou
                    .wait_timeout(estado, descanso.saturating_sub(parado))
                    .unwrap_or_else(PoisonError::into_inner);
            } else {
                return;
            }
        }
    }

    fn mudar(&self, mudanca: impl FnOnce(&mut Estado)) {
        mudanca(&mut self.estado());
        self.mudou.notify_all();
    }

    fn estado(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn esperar<'a>(&self, estado: MutexGuard<'a, Estado>) -> MutexGuard<'a, Estado> {
        self.mudou
            .wait(estado)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Trabalho {
    fn drop(&mut self) {
        self.0.mudar(|estado| {
            estado.trabalhos -= 1;
            estado.ultimo = Instant::now();
        });
    }
}

#[cfg(test)]
mod testes {
    use std::thread;

    use super::*;

    #[test]
    fn urgente_passa_na_frente_do_que_ja_estava_pronto() {
        let bancada = Bancada::nova();
        bancada.entregar(Pronto {
            pendente: Pendente {
                numero: 1,
                item: [1; 16].into(),
                conteudo: crate::Conteudo::Imagem("/a.png".into()),
            },
            leitura: Leitura::Frase("depois".into()),
            trabalho: bancada.comecar(),
        });
        let _chegada = bancada.pedir(Leitura::Frase("antes".into()));
        assert!(matches!(bancada.tarefa(), Tarefa::Urgente(_)));
        assert!(matches!(bancada.tarefa(), Tarefa::Pronto(_)));
    }

    #[test]
    fn nao_descansa_enquanto_ha_trabalho() {
        const DESCANSO: Duration = Duration::from_millis(50);
        const DEMORA: Duration = Duration::from_millis(200);
        let bancada = Bancada::nova();
        let trabalho = bancada.comecar();
        let comeco = Instant::now();
        let demorado = thread::spawn(move || {
            thread::sleep(DEMORA);
            drop(trabalho);
        });
        bancada.esperar_descanso(DESCANSO);
        assert!(comeco.elapsed() >= DEMORA + DESCANSO);
        demorado.join().unwrap();
    }
}
