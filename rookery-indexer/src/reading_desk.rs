use std::cell::OnceCell;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::collection::Acervo;
use crate::image::Imagem;
use crate::queue::Pendente;
use crate::workbench::{Bancada, Leitura, Pronto, Tarefa, Urgente};
use crate::{Conteudo, Falha, Leitor, Vetor};

const LETRAS_LIDAS: usize = 12_000;

pub(crate) type AbrirLeitor = Box<dyn Fn() -> Result<Box<dyn Leitor>, Falha> + Send>;

pub(crate) fn preparar(conteudo: Conteudo) -> Result<Leitura, Falha> {
    match conteudo {
        Conteudo::Texto { titulo, texto } => Ok(Leitura::Texto { titulo, texto }),
        Conteudo::Documento {
            titulo,
            texto,
            arquivo,
        } => Ok(Leitura::Texto {
            titulo,
            texto: [texto, texto_do_arquivo(&arquivo)]
                .into_iter()
                .filter(|parte| !parte.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        }),
        Conteudo::Imagem(caminho) => Imagem::abrir(&caminho).map(Leitura::Imagem),
    }
}

fn texto_do_arquivo(arquivo: &Path) -> String {
    let e_pdf = arquivo
        .extension()
        .is_some_and(|tipo| tipo.eq_ignore_ascii_case("pdf"));
    if e_pdf {
        return rookery_macos::texto_do_pdf(arquivo, LETRAS_LIDAS).unwrap_or_default();
    }
    let mut comeco = Vec::new();
    let _so_a_parte_que_deu_para_ler = File::open(arquivo)
        .and_then(|arquivo| arquivo.take(LETRAS_LIDAS as u64).read_to_end(&mut comeco));
    String::from_utf8_lossy(&comeco).into_owned()
}

pub(crate) fn preparar_a_fila(bancada: &Arc<Bancada>, acervo: &Mutex<Acervo>) {
    loop {
        bancada.esperar_o_fundo();
        let vistas = bancada.novidades();
        let proximo = trancar(acervo).proximo_da_fila();
        let Ok(Some(pendente)) = proximo else {
            bancada.esperar_novidade(vistas);
            continue;
        };
        let trabalho = bancada.comecar();
        match preparar(pendente.conteudo.clone()) {
            Ok(leitura) => bancada.entregar(Pronto {
                pendente,
                leitura,
                trabalho,
            }),
            Err(falha) => guardar(acervo, &pendente, Err(falha)),
        }
    }
}

pub(crate) struct Mesa {
    bancada: Arc<Bancada>,
    acervo: Arc<Mutex<Acervo>>,
    abrir: AbrirLeitor,
    leitor: OnceCell<Box<dyn Leitor>>,
}

impl Mesa {
    pub fn nova(bancada: Arc<Bancada>, acervo: Arc<Mutex<Acervo>>, abrir: AbrirLeitor) -> Self {
        Self {
            bancada,
            acervo,
            abrir,
            leitor: OnceCell::new(),
        }
    }

    pub fn trabalhar(&self) {
        loop {
            match self.bancada.tarefa() {
                Tarefa::Urgente(urgente) => self.responder(urgente),
                Tarefa::Pronto(pronto) => self.indexar(pronto),
            }
        }
    }

    fn responder(&self, urgente: Urgente) {
        let vetor = self
            .leitor()
            .and_then(|leitor| ler(leitor, &urgente.leitura, &mut || {}));
        let _quem_pediu_foi_embora = urgente.resposta.send(vetor);
    }

    fn indexar(&self, pronto: Pronto) {
        let Pronto {
            pendente,
            leitura,
            trabalho,
        } = pronto;
        match self.leitor() {
            Ok(leitor) => {
                let vetor = ler(leitor, &leitura, &mut || self.atender_urgentes());
                if matches!(vetor, Err(Falha::Modelo(_))) {
                    self.bancada.parar_o_fundo();
                }
                guardar(&self.acervo, &pendente, vetor);
            }
            Err(_) => {
                self.bancada.parar_o_fundo();
                let _tenta_na_proxima_vez = trancar(&self.acervo).devolver(&pendente);
            }
        }
        drop(trabalho);
        self.bancada.avisar();
    }

    fn atender_urgentes(&self) {
        while let Some(urgente) = self.bancada.urgente() {
            self.responder(urgente);
        }
    }

    fn leitor(&self) -> Result<&dyn Leitor, Falha> {
        if let Some(leitor) = self.leitor.get() {
            return Ok(leitor.as_ref());
        }
        let leitor = (self.abrir)()?;
        Ok(self.leitor.get_or_init(|| leitor).as_ref())
    }
}

fn ler(leitor: &dyn Leitor, leitura: &Leitura, pausa: &mut dyn FnMut()) -> Result<Vetor, Falha> {
    match leitura {
        Leitura::Frase(frase) => leitor.ler_frase(frase),
        Leitura::Texto { titulo, texto } => leitor.ler_texto(titulo.as_deref(), texto, pausa),
        Leitura::Imagem(imagem) => leitor.ler_imagem(imagem, pausa),
    }
}

fn guardar(acervo: &Mutex<Acervo>, pendente: &Pendente, lido: Result<Vetor, Falha>) {
    let mut acervo = trancar(acervo);
    let guardado = match lido {
        Ok(vetor) => acervo.concluir(pendente, &vetor),
        Err(Falha::Ilegivel(motivo)) => acervo.recusar(pendente, &motivo),
        Err(falha) => Err(falha),
    };
    if guardado.is_err() {
        acervo.soltar(pendente);
    }
}

pub(crate) fn trancar(acervo: &Mutex<Acervo>) -> MutexGuard<'_, Acervo> {
    acervo.lock().unwrap_or_else(PoisonError::into_inner)
}
