use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone)]
pub enum Resposta {
    Corpo(Vec<u8>),
    Codigo(u16),
    Cortada { inteiro: usize, enviado: Vec<u8> },
    SemFim,
}

#[derive(Default)]
struct Balcao {
    respostas: HashMap<String, Resposta>,
    pedidos: usize,
}

pub struct Servidor {
    porta: u16,
    balcao: Arc<Mutex<Balcao>>,
}

impl Servidor {
    pub fn abrir() -> Self {
        let escuta = TcpListener::bind("127.0.0.1:0").expect("há uma porta livre neste Mac");
        let porta = escuta.local_addr().expect("a porta foi aberta").port();
        let balcao = Arc::new(Mutex::new(Balcao::default()));
        let atendente = Arc::clone(&balcao);
        thread::spawn(move || {
            for conexao in escuta.incoming().flatten() {
                let balcao = Arc::clone(&atendente);
                thread::spawn(move || atender(&conexao, &balcao));
            }
        });
        Self { porta, balcao }
    }

    pub fn endereco(&self) -> String {
        format!("http://127.0.0.1:{}", self.porta)
    }

    pub fn responder(&self, caminho: &str, resposta: Resposta) {
        self.balcao
            .lock()
            .expect("nenhum atendente caiu")
            .respostas
            .insert(caminho.to_owned(), resposta);
    }

    pub fn pedidos(&self) -> usize {
        self.balcao.lock().expect("nenhum atendente caiu").pedidos
    }
}

fn atender(conexao: &TcpStream, balcao: &Mutex<Balcao>) -> Option<()> {
    let mut leitura = BufReader::new(conexao);
    let mut pedido = String::new();
    leitura.read_line(&mut pedido).ok()?;
    let mut cabecalho = String::from("x");
    while !cabecalho.trim().is_empty() {
        cabecalho.clear();
        leitura.read_line(&mut cabecalho).ok()?;
    }
    let caminho = pedido.split(' ').nth(1)?;
    let resposta = {
        let mut balcao = balcao.lock().ok()?;
        balcao.pedidos += 1;
        balcao.respostas.get(caminho).cloned()
    };
    escrever(conexao, resposta.unwrap_or(Resposta::Codigo(404)))
}

fn escrever(mut conexao: &TcpStream, resposta: Resposta) -> Option<()> {
    let topo = |codigo: u16, tamanho: usize| {
        format!("HTTP/1.1 {codigo} x\r\nContent-Length: {tamanho}\r\nConnection: close\r\n\r\n")
    };
    match resposta {
        Resposta::Corpo(corpo) => {
            conexao.write_all(topo(200, corpo.len()).as_bytes()).ok()?;
            conexao.write_all(&corpo).ok()
        }
        Resposta::Codigo(codigo) => conexao.write_all(topo(codigo, 0).as_bytes()).ok(),
        Resposta::Cortada { inteiro, enviado } => {
            conexao.write_all(topo(200, inteiro).as_bytes()).ok()?;
            conexao.write_all(&enviado).ok()?;
            thread::sleep(Duration::from_millis(50));
            Some(())
        }
        Resposta::SemFim => {
            conexao
                .write_all(b"HTTP/1.1 200 x\r\nConnection: close\r\n\r\n")
                .ok()?;
            let bloco = vec![b' '; 1024 * 1024];
            loop {
                conexao.write_all(&bloco).ok()?;
            }
        }
    }
}
