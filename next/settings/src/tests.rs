#![allow(clippy::unwrap_used)]

use super::*;

const FILES: Assets = &[
    ("/", "text/html", b"viewer"),
    ("/view.js", "text/javascript", b"export {}"),
    ("/view.css", "text/css", b"body {}"),
    ("/view.wasm", "application/wasm", b"\0asm"),
];
const HOST: &str = "127.0.0.1:4321";
const ORIGIN: &str = "http://127.0.0.1:4321";

fn echo(path: &str, _: u64, _: u64, _: &str) -> Value {
    Value::from(path)
}

fn viewer() -> Viewer<'static> {
    Viewer {
        host: HOST.into(),
        origin: ORIGIN.into(),
        token: "test".into(),
        assets: FILES,
        api: &echo,
        access: Access::ServiceEditor,
        until: Instant::now() + FIRST,
    }
}

fn post(path: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: {HOST}\r\nOrigin: {ORIGIN}\r\n\
         X-Keyrx: test\r\nSec-Fetch-Site: same-origin\r\nContent-Length: 0\r\n\r\n"
    )
}

#[test]
fn desktop_navigation_and_local_assets_do_not_extend_the_session() {
    let mut v = viewer();
    let until = v.until;
    let open = format!(
        "GET / HTTP/1.1\r\nHost: {HOST}\r\nSec-Fetch-Site: none\r\n\
         Sec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n\r\n"
    );
    let response = v.answer(open.as_bytes()).unwrap();
    assert_eq!(response.body.as_ref(), b"viewer");
    for &(path, mime, data) in FILES {
        for extra in [
            "",
            "Sec-Fetch-Site: same-origin\r\n",
            "Origin: http://127.0.0.1:4321\r\n",
        ] {
            let get = format!("GET {path} HTTP/1.1\r\nHost: {HOST}\r\n{extra}\r\n");
            let reply = v.answer(get.as_bytes()).unwrap();
            assert_eq!(reply.body.as_ref(), data);
            assert!(reply.head.contains(&format!("Content-Type: {mime}\r\n")));
            assert!(reply
                .head
                .contains(&format!("Content-Length: {}\r\n", data.len())));
        }
    }
    assert_eq!(v.until, until);
}

#[test]
fn get_refuses_other_sites_frames_and_unlisted_paths() {
    let mut v = viewer();
    for extra in [
        "Origin: null",
        "Origin: http://127.0.0.1:4322",
        "Origin: https://example.invalid",
        "Sec-Fetch-Site: same-site",
        "Sec-Fetch-Site: cross-site",
        "Sec-Fetch-Site: none\r\nSec-Fetch-Mode: no-cors",
        "Sec-Fetch-Site: none\r\nSec-Fetch-Dest: iframe",
        "Sec-Fetch-Site: same-origin\r\nSec-Fetch-Site: cross-site",
        "Host: localhost:4321",
    ] {
        let get = format!("GET / HTTP/1.1\r\nHost: {HOST}\r\n{extra}\r\n\r\n");
        assert!(v.answer(get.as_bytes()).is_err(), "{extra}");
    }
    for path in [
        "/state",
        "/close",
        "/?",
        "/../view.js",
        "/%76iew.js",
        "//",
        "/view.js?v=1",
    ] {
        let get = format!("GET {path} HTTP/1.1\r\nHost: {HOST}\r\n\r\n");
        assert!(v.answer(get.as_bytes()).is_err(), "{path}");
    }
    assert!(v
        .answer(b"GET / HTTP/1.1\r\nHost: localhost:4321\r\n\r\n")
        .is_err());
}

#[test]
fn only_the_listed_api_calls_refresh_the_deadline_and_keep_the_slash() {
    for path in [
        "/state", "/preview", "/reload", "/prepare", "/try", "/renew", "/end",
    ] {
        let mut v = viewer();
        let before = Instant::now();
        let reply = v.answer(post(path).as_bytes()).unwrap();
        assert!(v.until >= before + IDLE);
        assert_eq!(serde_json::from_slice::<String>(&reply.body).unwrap(), path);
        assert!(reply.head.contains("Content-Type: application/json\r\n"));
    }
    let mut v = viewer();
    let without_metadata = post("/state").replace("Sec-Fetch-Site: same-origin\r\n", "");
    assert!(v.answer(without_metadata.as_bytes()).is_ok());
    let close = post("/close").replace("Content-Length: 0\r\n", "");
    let reply = v.answer(close.as_bytes()).unwrap();
    assert_eq!(reply.body.as_ref(), br#"{"ok":true}"#);
    assert!(v.until <= Instant::now());
}

#[test]
fn generation_and_attempt_are_separate_unambiguous_numbers() {
    let mut v = viewer();
    v.api = &|_, attempt, revision, _| Value::from(attempt * 100 + revision);
    let request = |extra| {
        post("/prepare").replace(
            "Content-Length: 0",
            &format!("X-Keyrx-Attempt: 4\r\nX-Keyrx-Revision: 7\r\n{extra}Content-Length: 0"),
        )
    };
    assert_eq!(
        v.answer(request("").as_bytes()).unwrap().body.as_ref(),
        b"407"
    );
    for extra in ["x-keyrx-revision: 8\r\n", "x-keyrx-attempt: 4\r\n"] {
        assert!(v.answer(request(extra).as_bytes()).is_err());
    }
}

#[derive(Default)]
struct SlowReader(Vec<u8>);

impl Write for SlowReader {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let part = buf.get(..7).unwrap_or(buf);
        self.0.write(part)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn replies_resume_at_the_right_byte_after_short_writes() {
    let mut reply = viewer().answer(post("/state").as_bytes()).unwrap();
    let expected = format!("{}\"/state\"", reply.head);
    let mut wire = SlowReader::default();
    while reply.send(&mut wire).unwrap() {
        assert!(!wire.0.is_empty() && wire.0.len() < expected.len());
    }
    assert_eq!(wire.0, expected.as_bytes());
}

#[test]
fn large_json_replies_stop_at_the_limit() {
    let mut body = JsonBody(vec![0; MAX_JSON - 1]);
    body.write_all(b"a").unwrap();
    assert!(body.write_all(b"b").is_err());
    assert_eq!(body.0.len(), MAX_JSON);
}

#[test]
fn invalid_calls_cannot_keep_the_server_alive_or_close_it() {
    let mut v = viewer();
    let until = v.until;
    for path in [
        "/", "/state/", "/state?x", "/State", "/view.js", "/%65nd", "/other",
    ] {
        assert!(v.answer(post(path).as_bytes()).is_err());
    }
    for path in ["/close", "/reload"] {
        let good = post(path);
        for (from, to) in [
            ("POST", "OPTIONS"),
            ("POST", "PUT"),
            ("HTTP/1.1", "HTTP/1.0"),
            ("Host:", "Other:"),
            ("Host: 127.0.0.1", "Host: localhost"),
            ("Origin:", "Other:"),
            (ORIGIN, "null"),
            (ORIGIN, "http://127.0.0.1:4322"),
            (ORIGIN, "https://127.0.0.1:4321"),
            ("same-origin", "same-site"),
            ("same-origin", "cross-site"),
            ("same-origin", "none"),
            ("X-Keyrx:", "Other:"),
            ("test", "Test"),
            ("test", "test2"),
            ("test", "tes"),
        ] {
            assert!(
                v.answer(good.replace(from, to).as_bytes()).is_err(),
                "{from}"
            );
            assert_eq!(v.until, until);
        }
    }
}

#[test]
fn repeated_fields_and_ambiguous_message_lengths_are_rejected() {
    let mut v = viewer();
    let good = post("/try");
    for extra in [
        "hOsT: 127.0.0.1:4321",
        "ORIGIN: http://127.0.0.1:4321",
        "x-keyrx: test",
        "sec-fetch-site: same-origin",
        "content-length: 0",
        "Transfer-Encoding: chunked",
        "Transfer-Encoding: identity",
        "Expect: 100-continue",
        "Upgrade: websocket",
        "Trailer: X-Keyrx",
        "Invalid Header: field",
        " folded",
    ] {
        let bad = good.replace("\r\n\r\n", &format!("\r\n{extra}\r\n\r\n"));
        assert!(v.answer(bad.as_bytes()).is_err(), "{extra}");
    }
    for length in ["1", "-1", "00", "0, 0", ""] {
        let bad = good.replace("Length: 0", &format!("Length: {length}"));
        assert!(v.answer(bad.as_bytes()).is_err());
    }
    assert!(v.answer(format!("{good}x").as_bytes()).is_err());
    assert!(v.answer(format!("{good}{good}").as_bytes()).is_err());
    let too_many = good.replace("Host:", &format!("{}Host:", "Other: x\r\n".repeat(48)));
    assert!(v.answer(too_many.as_bytes()).is_err());
}

#[test]
fn a_split_header_is_fine_but_bad_lines_extra_bytes_and_oversize_are_not() {
    let mut input = Vec::new();
    assert_eq!(read_head(&mut input, b"GET / HTTP/1.1\r"), Ok(false));
    assert_eq!(
        read_head(&mut input, b"\nHost: 127.0.0.1:4321\r\n\r"),
        Ok(false)
    );
    assert_eq!(read_head(&mut input, b"\n"), Ok(true));
    assert!(viewer().answer(&input).is_ok());
    for raw in ["x\n\n", "x\ry", "\r\nx", "x\r\n\r\nbody"] {
        assert_eq!(read_head(&mut Vec::new(), raw.as_bytes()), Err(BAD));
    }
    let mut full = vec![b'a'; MAX_HEAD - 1];
    assert_eq!(read_head(&mut full, b"x"), Err(BAD));
    assert_eq!(read_head(&mut full, b"more"), Err(BAD));
}

#[test]
fn all_responses_keep_the_page_local_and_disable_caching() {
    let mut v = viewer();
    let asset = v
        .answer(b"GET / HTTP/1.1\r\nHost: 127.0.0.1:4321\r\n\r\n")
        .unwrap();
    let json = v.answer(post("/state").as_bytes()).unwrap();
    for response in [asset, json, Response::error(DENIED)] {
        for required in [
            "Connection: close",
            "Cache-Control: no-store",
            "X-Content-Type-Options: nosniff",
            "Cross-Origin-Resource-Policy: same-origin",
            "Content-Security-Policy: default-src 'none'",
            "frame-ancestors 'none'",
            "script-src 'self' 'wasm-unsafe-eval'",
            "connect-src 'self'",
            "style-src 'self'",
        ] {
            assert!(response.head.contains(required), "{required}");
        }
        for forbidden in [
            "Access-Control-",
            "Set-Cookie",
            "unsafe-inline",
            "'unsafe-eval'",
        ] {
            assert!(!response.head.contains(forbidden));
        }
    }
}

#[test]
fn launch_failure_returns_immediately_without_disclosing_the_token() {
    let mut url = String::new();
    let error = serve(
        |link| {
            url = link.to_owned();
            false
        },
        FILES,
        |_, _, _, _| Value::Null,
    )
    .unwrap_err();
    let (origin, token) = url.split_once("/#").unwrap();
    assert!(origin.starts_with("http://127.0.0.1:"));
    assert_eq!(token.len(), 64);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(new_token().unwrap() != token);
    assert!(!error.to_string().contains(token));
}

fn exchange(host: &str, request: &str) -> String {
    let mut stream = TcpStream::connect(host).unwrap();
    let timeout = Some(Duration::from_secs(2));
    stream.set_read_timeout(timeout).unwrap();
    stream.set_write_timeout(timeout).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

#[test]
fn expired_connections_and_sessions_discard_even_a_ready_request() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut writer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (stream, _) = listener.accept().unwrap();
    stream.set_nonblocking(true).unwrap();
    writer.write_all(post("/reload").as_bytes()).unwrap();
    let mut v = viewer();
    let mut client = Client {
        stream,
        input: Vec::new(),
        deadline: Instant::now(),
        reply: None,
    };
    assert!(!client.poll(&mut v));
    client.deadline = Instant::now() + FIRST;
    v.until = Instant::now();
    assert!(!client.poll(&mut v));
    assert!(client.input.is_empty());
    assert!(v.until <= Instant::now());
}

#[test]
fn a_spare_browser_connection_does_not_delay_requests_or_shutdown() {
    use std::sync::mpsc::channel;
    let (url_tx, url_rx) = channel();
    let (done_tx, done_rx) = channel();
    let server = std::thread::spawn(move || {
        let result = serve(|url| url_tx.send(url.to_owned()).is_ok(), FILES, echo);
        let _ = done_tx.send(result);
    });
    let wait = Duration::from_secs(2);
    let url = url_rx.recv_timeout(wait).unwrap();
    let (origin, token) = url.split_once("/#").unwrap();
    let host = origin.strip_prefix("http://").unwrap();
    let _spare = TcpStream::connect(host).unwrap();
    let get = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
    assert!(exchange(host, &get).ends_with("\r\n\r\nviewer"));
    let call = |path| exchange(host, &post(path).replace(HOST, host).replace("test", token));
    assert!(call("/state").ends_with("\r\n\r\n\"/state\""));
    assert!(call("/close").ends_with("\r\n\r\n{\"ok\":true}"));
    done_rx.recv_timeout(wait).unwrap().unwrap();
    server.join().unwrap();
}

#[test]
fn editing_requires_a_separate_launcher_and_the_same_origin_and_token() {
    let mut v = viewer();
    for path in ["/draft", "/save"] {
        let req = post(path).replace("Content-Length:", "X-Keyrx-Edit: {}\r\nContent-Length:");
        v.access = Access::ReadOnly;
        assert!(v.answer(req.as_bytes()).is_err());
        v.access = Access::FileEditor;
        assert!(v.answer(req.as_bytes()).is_ok());
        for bad in [
            post(path),
            req.replace("test", "wrong"),
            req.replace("same-origin", "cross-site"),
            req.replace(ORIGIN, "null"),
            req.replace("X-Keyrx-Edit:", "X-Keyrx-Edit: {}\r\nX-Keyrx-Edit:"),
            req.replace("{}", &"a".repeat(4097)),
            req.replace("Length: 0", "Length: 1"),
            req.replace(path, "/state"),
            req.replace(path, "/apply"),
        ] {
            assert!(v.answer(bad.as_bytes()).is_err());
        }
    }
}

#[test]
fn only_an_authenticated_file_editor_can_extend_a_draft_without_calling_the_adapter() {
    let mut v = viewer();
    let ping = post("/ping");
    let before = v.until;
    for access in [Access::ReadOnly, Access::ServiceEditor] {
        v.access = access;
        assert!(v.answer(ping.as_bytes()).is_err());
    }
    v.access = Access::FileEditor;
    for bad in [
        ping.replace("test", "wrong"),
        ping.replace("X-Keyrx:", "X-Keyrx-Edit: restore\r\nX-Keyrx:"),
        ping.replace("same-origin", "cross-site"),
    ] {
        assert!(v.answer(bad.as_bytes()).is_err());
    }
    assert_eq!(v.until, before);
    let reply = v.answer(ping.as_bytes()).unwrap();
    assert_eq!(reply.body.as_ref(), br#"{"ok":true}"#);
    assert!(v.until > before);
}

#[test]
fn service_operations_cannot_be_requested_from_other_launchers() {
    let mut v = viewer();
    for access in [Access::ReadOnly, Access::FileEditor] {
        v.access = access;
        assert!(v.answer(post("/state").as_bytes()).is_ok());
        for route in [
            "/prepare",
            "/try",
            "/register",
            "/row",
            "/reload",
            "/layout",
            "/layouts",
            "/preview",
            "/end",
            "/renew",
            "/save",
            "/draft",
        ] {
            assert!(v.answer(post(route).as_bytes()).is_err());
        }
    }
}
