use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

const FIXTURE_HTML: &str = include_str!("../fixtures/fixture.html");
const STYLED_HTML: &str = include_str!("../fixtures/styled.html");
const CASCADE_HTML: &str = include_str!("../fixtures/cascade.html");
const JS_REWRITE_HTML: &str = include_str!("../fixtures/js-rewrite.html");
const JS_ORDER_HTML: &str = include_str!("../fixtures/js-order.html");
const JS_ERROR_HTML: &str = include_str!("../fixtures/js-error.html");
const JS_EXTERNAL_HTML: &str = include_str!("../fixtures/js-external.html");
const EXTERNAL_SCRIPT_JS: &str = include_str!("../fixtures/external-script.js");
const JS_BUSY_HTML: &str = include_str!("../fixtures/js-busy.html");
const JS_HEAP_HTML: &str = include_str!("../fixtures/js-heap.html");
const JS_TIMER_BUSY_HTML: &str = include_str!("../fixtures/js-timer-busy.html");
const LAYOUT_HTML: &str = include_str!("../fixtures/layout.html");
const LAYOUT_ERRORS_HTML: &str = include_str!("../fixtures/layout-errors.html");
const LAYOUT_RAF_BUSY_HTML: &str = include_str!("../fixtures/layout-raf-busy.html");
const LAYOUT_RESIZE_BUSY_HTML: &str = include_str!("../fixtures/layout-resize-busy.html");
const LAYOUT_HEAP_HTML: &str = include_str!("../fixtures/layout-heap.html");
const HUGE_BYTES: usize = 24 * 1024 * 1024;

pub struct FixtureServer {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl FixtureServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
        let address = listener.local_addr().expect("fixture server address");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            for stream in listener.incoming() {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(stream) = stream {
                    let _ = serve(stream);
                }
            }
        });
        Self {
            address,
            stop,
            handle: Some(handle),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.address, path)
    }
}

impl Drop for FixtureServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut cookie = String::new();
    loop {
        let mut header = String::new();
        let read = reader.read_line(&mut header)?;
        if read == 0 || header == "\r\n" || header == "\n" {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("cookie")
        {
            cookie = value.trim().to_owned();
        }
    }
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    let mut extra_headers = String::new();
    let (status, content_type, body): (&str, &str, Vec<u8>) = match path {
        "/fixture.html" | "/" => (
            "200 OK",
            "text/html; charset=utf-8",
            FIXTURE_HTML.as_bytes().to_vec(),
        ),
        "/styled.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            STYLED_HTML.as_bytes().to_vec(),
        ),
        "/cascade.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            CASCADE_HTML.as_bytes().to_vec(),
        ),
        "/js-rewrite.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_REWRITE_HTML.as_bytes().to_vec(),
        ),
        "/js-order.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_ORDER_HTML.as_bytes().to_vec(),
        ),
        "/js-error.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_ERROR_HTML.as_bytes().to_vec(),
        ),
        "/js-external.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_EXTERNAL_HTML.as_bytes().to_vec(),
        ),
        "/external-script.js" => (
            "200 OK",
            "text/javascript; charset=utf-8",
            EXTERNAL_SCRIPT_JS.as_bytes().to_vec(),
        ),
        "/js-busy.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_BUSY_HTML.as_bytes().to_vec(),
        ),
        "/js-heap.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_HEAP_HTML.as_bytes().to_vec(),
        ),
        "/js-timer-busy.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            JS_TIMER_BUSY_HTML.as_bytes().to_vec(),
        ),
        "/layout.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            LAYOUT_HTML.as_bytes().to_vec(),
        ),
        "/layout-errors.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            LAYOUT_ERRORS_HTML.as_bytes().to_vec(),
        ),
        "/layout-raf-busy.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            LAYOUT_RAF_BUSY_HTML.as_bytes().to_vec(),
        ),
        "/layout-resize-busy.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            LAYOUT_RESIZE_BUSY_HTML.as_bytes().to_vec(),
        ),
        "/layout-heap.html" => (
            "200 OK",
            "text/html; charset=utf-8",
            LAYOUT_HEAP_HTML.as_bytes().to_vec(),
        ),
        "/set-cookie" => {
            extra_headers.push_str("Set-Cookie: sid=alpha; Path=/\r\n");
            (
                "200 OK",
                "text/html; charset=utf-8",
                b"<html><head><title>Cookie Set</title></head><body><h1>Cookie Set</h1></body></html>".to_vec(),
            )
        }
        "/echo-cookie" => {
            let value = if cookie.is_empty() {
                "none".to_owned()
            } else {
                cookie
            };
            let body = format!(
                "<html><head><title>Cookie {value}</title></head><body><h1>Cookie {value}</h1></body></html>"
            );
            ("200 OK", "text/html; charset=utf-8", body.into_bytes())
        }
        "/huge" => {
            let mut body = String::with_capacity(HUGE_BYTES + 128);
            body.push_str("<html><head><title>Huge</title></head><body><p>");
            body.push_str(&"x".repeat(HUGE_BYTES));
            body.push_str("</p></body></html>");
            ("200 OK", "text/html; charset=utf-8", body.into_bytes())
        }
        "/invalid-utf8" => (
            "200 OK",
            "text/html; charset=utf-8",
            b"\xff\xfe\xfd<html>".to_vec(),
        ),
        "/fail" => ("500 Internal Server Error", "text/plain", b"boom".to_vec()),
        _ => ("404 Not Found", "text/plain", b"missing".to_vec()),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}
