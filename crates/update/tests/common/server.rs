//! A small server inside the test, on 127.0.0.1.
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub enum Reply {
    /// The right length, then the body.
    Body(Vec<u8>),
    /// The same, with more lines in the head.
    With(Vec<u8>, Vec<String>),
    /// No length: what there is, then the end of the connection.
    Unsized(Vec<u8>),
    /// A length, and fewer bytes than it says.
    Broken(Vec<u8>, usize),
    /// Bytes until the other side goes away.
    Endless,
    /// A head and a few bytes, then nothing.
    Stall,
    Status(u16),
    Redirect(u16, String),
}

/// Each request: its path and the lines of its head.
type Log = Mutex<Vec<(String, Vec<String>)>>;

pub struct Server {
    pub port: u16,
    seen: Arc<Log>,
}

impl Server {
    pub fn start(route: impl Fn(&str, u16) -> Reply + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (log, route) = (seen.clone(), Arc::new(route));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, route) = (log.clone(), route.clone());
                std::thread::spawn(move || serve(stream, port, &log, &*route));
            }
        });
        Server { port, seen }
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The paths asked for, in order.
    pub fn paths(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.0.clone())
            .collect()
    }

    /// The head lines of every request.
    pub fn heads(&self) -> Vec<Vec<String>> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.1.clone())
            .collect()
    }
}

fn serve(stream: TcpStream, port: u16, log: &Log, route: &dyn Fn(&str, u16) -> Reply) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut out = stream;
    loop {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            if line == "\r\n" {
                break;
            }
            lines.push(line.trim_end().to_owned());
        }
        let path = lines[0].split(' ').nth(1).unwrap_or("").to_owned();
        let head = lines.split_off(1);
        log.lock().unwrap().push((path.clone(), head));
        if answer(&mut out, route(&path, port)).is_err() {
            return;
        }
    }
}

/// `Err` closes the connection.
fn answer(out: &mut TcpStream, reply: Reply) -> std::io::Result<()> {
    let done = || Err(std::io::ErrorKind::Other.into());
    match reply {
        Reply::Body(body) => answer(out, Reply::With(body, Vec::new())),
        Reply::With(body, extra) => {
            let extra: String = extra.iter().map(|l| format!("{l}\r\n")).collect();
            write!(
                out,
                "HTTP/1.1 200 OK\r\n{extra}Content-Length: {}\r\n\r\n",
                body.len()
            )?;
            out.write_all(&body)
        }
        Reply::Unsized(body) => {
            write!(out, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
            out.write_all(&body)?;
            done()
        }
        Reply::Broken(body, claimed) => {
            write!(out, "HTTP/1.1 200 OK\r\nContent-Length: {claimed}\r\n\r\n")?;
            out.write_all(&body)?;
            done()
        }
        Reply::Endless => {
            write!(out, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
            let block = [b'x'; 4096];
            for _ in 0..100_000 {
                out.write_all(&block)?;
            }
            done()
        }
        Reply::Stall => {
            write!(out, "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nabc")?;
            out.flush()?;
            std::thread::sleep(Duration::from_secs(20));
            done()
        }
        Reply::Status(code) => write!(out, "HTTP/1.1 {code} No\r\nContent-Length: 0\r\n\r\n"),
        Reply::Redirect(code, to) => {
            let location = if to.is_empty() {
                String::new()
            } else {
                format!("Location: {to}\r\n")
            };
            write!(
                out,
                "HTTP/1.1 {code} Moved\r\n{location}Set-Cookie: who=1\r\nContent-Length: 0\r\n\r\n"
            )
        }
    }
}
