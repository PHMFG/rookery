use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone)]
pub enum Response {
    Body(Vec<u8>),
    Status(u16),
    CutShort { full_length: usize, sent: Vec<u8> },
    Endless,
}

#[derive(Default)]
struct Desk {
    responses: HashMap<String, Response>,
    request_count: usize,
}

pub struct Server {
    port: u16,
    desk: Arc<Mutex<Desk>>,
}

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("há uma porta livre neste Mac");
        let port = listener.local_addr().expect("a porta foi aberta").port();
        let desk = Arc::new(Mutex::new(Desk::default()));
        let shared_desk = Arc::clone(&desk);
        thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let desk = Arc::clone(&shared_desk);
                thread::spawn(move || serve(&connection, &desk));
            }
        });
        Self { port, desk }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn set_response(&self, path: &str, response: Response) {
        self.desk
            .lock()
            .expect("nenhum atendente caiu")
            .responses
            .insert(path.to_owned(), response);
    }

    pub fn request_count(&self) -> usize {
        self.desk
            .lock()
            .expect("nenhum atendente caiu")
            .request_count
    }
}

fn serve(connection: &TcpStream, desk: &Mutex<Desk>) -> Option<()> {
    let mut reader = BufReader::new(connection);
    let mut request = String::new();
    reader.read_line(&mut request).ok()?;
    let mut header = String::from("x");
    while !header.trim().is_empty() {
        header.clear();
        reader.read_line(&mut header).ok()?;
    }
    let path = request.split(' ').nth(1)?;
    let response = {
        let mut desk = desk.lock().ok()?;
        desk.request_count += 1;
        desk.responses.get(path).cloned()
    };
    send(connection, response.unwrap_or(Response::Status(404)))
}

fn send(mut connection: &TcpStream, response: Response) -> Option<()> {
    let head = |code: u16, size: usize| {
        format!("HTTP/1.1 {code} x\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n")
    };
    match response {
        Response::Body(body) => {
            connection
                .write_all(head(200, body.len()).as_bytes())
                .ok()?;
            connection.write_all(&body).ok()
        }
        Response::Status(code) => connection.write_all(head(code, 0).as_bytes()).ok(),
        Response::CutShort { full_length, sent } => {
            connection
                .write_all(head(200, full_length).as_bytes())
                .ok()?;
            connection.write_all(&sent).ok()?;
            thread::sleep(Duration::from_millis(50));
            Some(())
        }
        Response::Endless => {
            connection
                .write_all(b"HTTP/1.1 200 x\r\nConnection: close\r\n\r\n")
                .ok()?;
            let chunk = vec![b' '; 1024 * 1024];
            loop {
                connection.write_all(&chunk).ok()?;
            }
        }
    }
}
