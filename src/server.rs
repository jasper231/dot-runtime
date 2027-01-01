use crate::status;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub const HTML: &str = include_str!(concat!(env!("OUT_DIR"), "/desktop.html"));
pub const FLOAT_HTML: &str = include_str!("../assets/floating.html");
const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; img-src data:; base-uri 'none'; frame-ancestors 'none'";
const MAX_HTTP: usize = 16 * 1024;
const MAX_CONN: usize = 32;
const IO_TIMEOUT: Duration = Duration::from_secs(2);

pub struct Server {
    port: u16,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start(path: PathBuf, port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        let worker = thread::Builder::new()
            .name("local-status".into())
            .spawn(move || {
                let clients = Arc::new(AtomicUsize::new(0));
                while !stop.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if clients.fetch_add(1, Ordering::AcqRel) >= MAX_CONN {
                                clients.fetch_sub(1, Ordering::AcqRel);
                                continue;
                            }
                            let lease = ClientLease(Arc::clone(&clients));
                            let path = path.clone();
                            let stop = Arc::clone(&stop);
                            let _ = thread::Builder::new().name("local-client".into()).spawn(
                                move || {
                                    let _lease = lease;
                                    let _ = serve_client(stream, port, &path, &stop);
                                },
                            );
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(25))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            port,
            stopped,
            worker: Some(worker),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(thread) = self.worker.take() {
            let _ = thread.join();
        }
    }
}

struct ClientLease(Arc<AtomicUsize>);
impl Drop for ClientLease {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn write_response(stream: &mut TcpStream, code: &str, mime: &str, body: &[u8]) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {code}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {CSP}\r\n\r\n",
        body.len(),
    )?;
    stream.write_all(body)
}

fn reject(stream: &mut TcpStream, code: &str) -> io::Result<()> {
    write_response(stream, code, "text/plain; charset=utf-8", code.as_bytes())
}

fn serve_client(
    mut stream: TcpStream,
    port: u16,
    path: &Path,
    stop: &AtomicBool,
) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let begin = Instant::now();
    let mut bytes = Vec::with_capacity(2048);
    let mut scratch = [0; 2048];
    while !bytes.windows(4).any(|x| x == b"\r\n\r\n") {
        if bytes.len() >= MAX_HTTP || begin.elapsed() >= IO_TIMEOUT || stop.load(Ordering::Acquire)
        {
            return reject(&mut stream, "400 Bad Request");
        }
        let n = stream.read(&mut scratch)?;
        if n == 0 {
            return Ok(());
        }
        bytes.extend_from_slice(&scratch[..n]);
    }
    if bytes.len() > MAX_HTTP {
        return reject(&mut stream, "400 Bad Request");
    }
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    if !matches!(req.parse(&bytes), Ok(httparse::Status::Complete(_))) {
        return reject(&mut stream, "400 Bad Request");
    }
    let valid_v4 = format!("127.0.0.1:{port}");
    let valid_dns = format!("localhost:{port}");
    let mut hosts = req
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("host"));
    if !hosts
        .next()
        .is_some_and(|h| h.value == valid_v4.as_bytes() || h.value == valid_dns.as_bytes())
        || hosts.next().is_some()
    {
        return reject(&mut stream, "403 Forbidden");
    }
    if matches!(req.method, Some("POST" | "PUT" | "DELETE")) {
        return reject(&mut stream, "405 Method Not Allowed");
    }
    if req.method != Some("GET") {
        return reject(&mut stream, "501 Not Implemented");
    }
    let uri = req.path.unwrap_or("").split('?').next().unwrap_or("");
    match uri {
        "/" | "/index.html" => write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            HTML.as_bytes(),
        ),
        "/floating" => write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            FLOAT_HTML.as_bytes(),
        ),
        "/status.json" => match status::read(path) {
            Ok((raw, _)) => write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                &raw,
            ),
            Err(_) => reject(&mut stream, "503 Service Unavailable"),
        },
        "/events" => events(&mut stream, path, stop),
        _ => reject(&mut stream, "404 Not Found"),
    }
}

fn events(stream: &mut TcpStream, path: &Path, stop: &AtomicBool) -> io::Result<()> {
    // Close-delimited SSE over HTTP/1.0: no intermediary buffering or incomplete lengths.
    write!(stream, "HTTP/1.0 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {CSP}\r\n\r\n")?;
    let mut last = None;
    let mut heartbeat = Instant::now();
    while !stop.load(Ordering::Acquire) {
        let Ok((raw, value)) = status::read(path) else {
            stream.write_all(b"event: invalid\ndata: {}\n\n")?;
            return stream.flush();
        };
        let digest = Sha256::digest(raw);
        if last.as_ref() != Some(&digest) {
            let payload = serde_json::to_string(&value).map_err(io::Error::other)?;
            write!(stream, "id: {digest:x}\ndata: {payload}\n\n")?;
            stream.flush()?;
            last = Some(digest);
            heartbeat = Instant::now();
        }
        if heartbeat.elapsed() >= Duration::from_secs(10) {
            stream.write_all(b": heartbeat\n\n")?;
            stream.flush()?;
            heartbeat = Instant::now();
        }
        thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
