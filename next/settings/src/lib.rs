#![forbid(unsafe_code)]
//! A short-lived server for one settings window. Each connection carries one request.

use std::borrow::Cow;
#[cfg(target_os = "linux")]
mod peer;
mod review;
use review::new_token;
pub use review::Review;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use httparse::{Header, Request, Status};
use serde_json::Value;

#[cfg(test)]
mod tests;

type Assets = &'static [(&'static str, &'static str, &'static [u8])];
const FIRST: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(180);
const CLIENTS: usize = 16;
const MAX_HEAD: usize = 16384;
const MAX_JSON: usize = 8 * 1024 * 1024;
const BAD: &str = "400 Bad Request";
const DENIED: &str = "403 Forbidden";
const MISSING: &str = "404 Not Found";
const OK: &str = "200 OK";

/// The launcher chooses the available operations, never the browser.
#[derive(Clone, Copy, PartialEq)]
pub enum Access {
    ReadOnly,
    FileEditor,
    ServiceEditor,
}

/// Open the viewer and serve until it closes or stops calling the API.
/// The callback runs on this thread and should bound its own work.
///
/// # Errors
/// Returns an error if the socket, random token or browser cannot be set up,
/// or if the listener fails.
pub fn serve(
    open: impl FnOnce(&str) -> bool,
    assets: Assets,
    api: impl Fn(&str, u64, u64, &str) -> Value,
) -> io::Result<()> {
    serve_with(Access::ServiceEditor, open, assets, api)
}

/// Serve a fixed set of operations for this launch.
///
/// # Errors
/// Returns socket, entropy and launcher errors.
pub fn serve_with(
    access: Access,
    open: impl FnOnce(&str) -> bool,
    assets: Assets,
    api: impl Fn(&str, u64, u64, &str) -> Value,
) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let host = listener.local_addr()?.to_string();
    let origin = format!("http://{host}");
    let token = new_token()?;
    // The fragment stays in the browser. The page sends the token in a header.
    if !open(&format!("{origin}/#{token}")) {
        return Err(io::Error::other("Could not open the settings viewer"));
    }
    let mut viewer = Viewer {
        host,
        origin,
        token,
        assets,
        api: &api,
        access,
        until: Instant::now() + FIRST,
    };
    viewer.run(listener)
}

struct Viewer<'a> {
    host: String,
    origin: String,
    token: String,
    assets: Assets,
    api: &'a dyn Fn(&str, u64, u64, &str) -> Value,
    access: Access,
    until: Instant,
}

impl Viewer<'_> {
    fn run(&mut self, listener: TcpListener) -> io::Result<()> {
        let mut clients = Vec::new();
        let mut listening = Some(listener);
        loop {
            // Stop accepting, then finish replies including the one for /close.
            if Instant::now() >= self.until {
                listening = None;
            }
            if let Some(socket) = &listening {
                accept(socket, &mut clients)?;
            } else if clients.is_empty() {
                return Ok(());
            }
            clients.retain_mut(|client| client.poll(self));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn answer(&mut self, input: &[u8]) -> Result<Response, &'static str> {
        let mut headers = [httparse::EMPTY_HEADER; 48];
        let mut request = Request::new(&mut headers);
        let status = request.parse(input).map_err(|_| BAD)?;
        if status != Status::Complete(input.len()) || request.version != Some(1) {
            return Err(BAD);
        }
        let path = request.path.ok_or(BAD)?;
        let headers = request.headers;
        check_framing(headers)?;
        if field(headers, "Host")? != Some(self.host.as_bytes()) {
            return Err(DENIED);
        }
        let origin = field(headers, "Origin")?;
        let site = field(headers, "Sec-Fetch-Site")?;
        if origin.is_some_and(|o| o != self.origin.as_bytes()) {
            return Err(DENIED);
        }
        match request.method {
            Some("GET") => {
                check_get(headers, site, origin.is_some())?;
                self.asset(path)
            }
            Some("POST") if origin.is_some() && matches!(site, None | Some(b"same-origin")) => {
                if field(headers, "X-Keyrx")? != Some(self.token.as_bytes()) {
                    return Err(DENIED);
                }
                let edit = field(headers, "X-Keyrx-Edit")?;
                if self.access != Access::ServiceEditor {
                    match (self.access, path, edit) {
                        (_, "/state" | "/close", None)
                        | (Access::FileEditor, "/ping" | "/current", None) => (),
                        (Access::FileEditor, "/draft" | "/save", Some(d))
                            if (1..=4096).contains(&d.len()) && d.is_ascii() => {}
                        _ => return Err(MISSING),
                    }
                }
                let number = |key| match field(headers, key)? {
                    Some(bytes) => std::str::from_utf8(bytes)
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .ok_or(BAD),
                    None => Ok(0),
                };
                self.post(
                    path,
                    number("X-Keyrx-Attempt")?,
                    number("X-Keyrx-Revision")?,
                    std::str::from_utf8(edit.unwrap_or_default()).map_err(|_| BAD)?,
                )
            }
            _ => Err(DENIED),
        }
    }

    fn asset(&self, path: &str) -> Result<Response, &'static str> {
        let &(_, mime, bytes) = self.assets.iter().find(|a| a.0 == path).ok_or(MISSING)?;
        Ok(Response::with_policy(
            OK,
            mime,
            Cow::Borrowed(bytes),
            self.access != Access::ServiceEditor,
        ))
    }

    fn post(
        &mut self,
        path: &str,
        attempt: u64,
        revision: u64,
        data: &str,
    ) -> Result<Response, &'static str> {
        let body = match path {
            // Do not run the adapter: /state would discard an outstanding review.
            "/ping" if self.access == Access::FileEditor => {
                self.until = Instant::now() + IDLE;
                Cow::Borrowed(b"{\"ok\":true}".as_slice())
            }
            "/close" => {
                self.until = Instant::now();
                Cow::Borrowed(b"{\"ok\":true}".as_slice())
            }
            "/current" if self.access != Access::FileEditor => return Err(MISSING),
            "/state" | "/current" | "/preview" | "/reload" | "/prepare" | "/try" | "/renew"
            | "/end" | "/draft" | "/save" | "/layouts" | "/layout" | "/register" | "/row" => {
                self.until = Instant::now() + IDLE;
                let mut body = JsonBody(Vec::new());
                serde_json::to_writer(&mut body, &(self.api)(path, attempt, revision, data))
                    .map_err(|_| "500 Internal Server Error")?;
                Cow::Owned(body.0)
            }
            _ => return Err(MISSING),
        };
        Ok(Response::new(OK, "application/json", body))
    }
}

// Bound the space used by each reply even while encoding a large result.
struct JsonBody(Vec<u8>);

impl Write for JsonBody {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_JSON - self.0.len() {
            return Err(io::Error::other("Settings reply too large"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// Reject repeated fields even if their names differ only in case.
fn field<'a>(headers: &[Header<'a>], name: &str) -> Result<Option<&'a [u8]>, &'static str> {
    let mut found = headers.iter().filter(|h| h.name.eq_ignore_ascii_case(name));
    let value = found.next().map(|h| h.value);
    if found.next().is_some() {
        return Err(BAD);
    }
    Ok(value)
}

fn check_framing(headers: &[Header<'_>]) -> Result<(), &'static str> {
    for name in ["Transfer-Encoding", "Trailer", "Expect", "Upgrade"] {
        if field(headers, name)?.is_some() {
            return Err(BAD);
        }
    }
    if !matches!(field(headers, "Content-Length")?, None | Some(b"0")) {
        return Err(BAD);
    }
    Ok(())
}

fn check_get(
    headers: &[Header<'_>],
    site: Option<&[u8]>,
    origin: bool,
) -> Result<(), &'static str> {
    let mode = field(headers, "Sec-Fetch-Mode")?;
    let dest = field(headers, "Sec-Fetch-Dest")?;
    match site {
        Some(b"same-origin") => Ok(()),
        None if origin => Ok(()),
        // Opening the URL from the desktop has no referring site. Older
        // browsers may omit all three fetch metadata fields.
        None | Some(b"none")
            if !origin
                && matches!(mode, None | Some(b"navigate"))
                && matches!(dest, None | Some(b"document")) =>
        {
            Ok(())
        }
        _ => Err(DENIED),
    }
}

fn accept(listener: &TcpListener, clients: &mut Vec<Client>) -> io::Result<()> {
    for _ in clients.len()..CLIENTS {
        match listener.accept() {
            Ok((stream, _)) => {
                #[cfg(target_os = "linux")]
                if !peer::is_me(&stream) {
                    continue;
                }
                stream.set_nonblocking(true)?;
                clients.push(Client {
                    stream,
                    deadline: Instant::now() + Duration::from_secs(3),
                    input: Vec::new(),
                    reply: None,
                });
            }
            Err(e) => match e.kind() {
                ErrorKind::WouldBlock => break,
                ErrorKind::Interrupted
                | ErrorKind::ConnectionAborted
                | ErrorKind::ConnectionReset => {}
                _ => return Err(e),
            },
        }
    }
    Ok(())
}

struct Client {
    stream: TcpStream,
    deadline: Instant,
    input: Vec<u8>,
    reply: Option<Response>,
}

impl Client {
    // One step per socket. Browsers can open several sockets before sending
    // anything. A slow peer gets the same deadline even if it keeps sending.
    fn poll(&mut self, viewer: &mut Viewer<'_>) -> bool {
        let now = Instant::now();
        if now >= self.deadline || (self.reply.is_none() && now >= viewer.until) {
            return false;
        }
        match self.step(viewer) {
            Ok(keep) => keep,
            Err(e) => matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
        }
    }

    fn step(&mut self, viewer: &mut Viewer<'_>) -> io::Result<bool> {
        if let Some(reply) = &mut self.reply {
            return reply.send(&mut self.stream);
        }
        let mut buf = [0; MAX_HEAD];
        let n = self.stream.read(&mut buf)?;
        if n == 0 {
            return Ok(false);
        }
        let Some(chunk) = buf.get(..n) else {
            return Ok(false);
        };
        let mut reply = match read_head(&mut self.input, chunk) {
            Ok(false) => return Ok(true),
            Ok(true) => viewer.answer(&self.input).unwrap_or_else(Response::error),
            Err(status) => Response::error(status),
        };
        self.deadline = Instant::now() + Duration::from_secs(5);
        let result = reply.send(&mut self.stream);
        self.reply = Some(reply);
        result
    }
}

// Require CRLF even where httparse accepts a bare newline.
fn read_head(input: &mut Vec<u8>, chunk: &[u8]) -> Result<bool, &'static str> {
    if input.len() + chunk.len() > MAX_HEAD {
        return Err(BAD);
    }
    for (index, &byte) in chunk.iter().enumerate() {
        let after_cr = input.last() == Some(&b'\r');
        if (byte == b'\n') != after_cr || (input.is_empty() && byte == b'\r') {
            return Err(BAD);
        }
        input.push(byte);
        if input.ends_with(b"\r\n\r\n") {
            return if index + 1 == chunk.len() {
                Ok(true)
            } else {
                Err(BAD)
            };
        }
    }
    if input.len() == MAX_HEAD {
        return Err(BAD);
    }
    Ok(false)
}

struct Response {
    head: String,
    body: Cow<'static, [u8]>,
    sent: usize,
}

impl Response {
    fn error(status: &'static str) -> Self {
        Self::new(status, "application/json", Cow::Borrowed(b"{}"))
    }

    fn new(status: &str, mime: &str, body: Cow<'static, [u8]>) -> Self {
        Self::with_policy(status, mime, body, false)
    }

    fn with_policy(status: &str, mime: &str, body: Cow<'static, [u8]>, inline_wasm: bool) -> Self {
        let size = body.len();
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {size}\r\n\
             Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: same-origin\r\n\
             X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
             Cross-Origin-Resource-Policy: same-origin\r\nCross-Origin-Opener-Policy: same-origin\r\n\
             Content-Security-Policy: default-src 'none'; base-uri 'none'; form-action 'none'; \
             frame-ancestors 'none'; connect-src 'self'{}; style-src 'self'; worker-src 'none'; \
             script-src 'self' 'wasm-unsafe-eval'\r\n\r\n", if inline_wasm { " data:" } else { "" }
        );
        Self {
            head,
            body,
            sent: 0,
        }
    }

    fn send(&mut self, stream: &mut impl Write) -> io::Result<bool> {
        // Let a large module make progress without holding up the other sockets.
        for _ in 0..8 {
            let next = if self.sent < self.head.len() {
                self.head.as_bytes().get(self.sent..)
            } else {
                self.body.get(self.sent - self.head.len()..)
            };
            let written = stream.write(next.unwrap_or_default())?;
            self.sent += written;
            if written == 0 || self.sent == self.head.len() + self.body.len() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
