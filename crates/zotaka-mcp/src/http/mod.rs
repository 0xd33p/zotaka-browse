mod request;
mod response;

use request::ParseFailure;
pub use request::{HttpHeaders, HttpRequest};
use response::HttpReply;

use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::jsonrpc;
use crate::mcp::Server;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn request_stop(_signal: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

pub struct HttpOutcome {
    pub status: u16,
    pub body: Option<Value>,
    pub mint_session: Option<String>,
}

impl HttpOutcome {
    pub fn json(status: u16, body: Value) -> Self {
        Self {
            status,
            body: Some(body),
            mint_session: None,
        }
    }

    pub fn empty(status: u16) -> Self {
        Self {
            status,
            body: None,
            mint_session: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AcceptMode {
    Json,
    Sse,
    Unsupported,
}

pub fn serve(server: &Server, address: &str) -> Result<(), String> {
    STOP.store(false, Ordering::SeqCst);
    let listener =
        TcpListener::bind(address).map_err(|error| format!("failed to bind {address}: {error}"))?;
    let local = listener
        .local_addr()
        .map_err(|error| format!("failed to read listener address: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("failed to configure listener: {error}"))?;
    install_signal_handlers();
    eprintln!("zotaka-mcp: listening on http://{local}/mcp");
    let _ = io::stderr().flush();
    thread::scope(|scope| {
        while !STOP.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    scope.spawn(move || handle_connection(stream, server));
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    eprintln!("zotaka-mcp: accept failed: {error}");
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }
    });
    Ok(())
}

fn install_signal_handlers() {
    unsafe {
        libc::signal(
            libc::SIGINT,
            request_stop as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGTERM,
            request_stop as *const () as libc::sighandler_t,
        );
    }
}

fn handle_connection(mut stream: TcpStream, server: &Server) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    let reply = match route(&mut stream, server) {
        Ok(reply) => reply,
        Err(failure) => HttpReply::text(failure.status, &failure.message),
    };
    let _ = response::write(&mut stream, &reply);
}

fn route(stream: &mut TcpStream, server: &Server) -> Result<HttpReply, ParseFailure> {
    let (request, mcp_headers) = request::read(stream)?;
    if !origin_allowed(request.header("origin")) {
        return Ok(HttpReply::json(
            403,
            &jsonrpc::error_response(
                Value::Null,
                jsonrpc::INVALID_REQUEST,
                "Forbidden origin",
                None,
            ),
        ));
    }
    if request.path != "/mcp" {
        return Ok(HttpReply::text(404, "not found"));
    }
    match request.method.as_str() {
        "POST" => handle_post(server, &request, &mcp_headers),
        "DELETE" => {
            let outcome = server.handle_http_delete(&mcp_headers);
            let status = outcome.status;
            let mut reply = reply_from_outcome(outcome, AcceptMode::Json);
            if status == 405 {
                reply = reply.header("Allow", "POST, DELETE");
            }
            Ok(reply)
        }
        "GET" => Ok(HttpReply::empty(405).header("Allow", "POST, DELETE")),
        _ => Ok(HttpReply::empty(405).header("Allow", "POST, DELETE")),
    }
}

fn handle_post(
    server: &Server,
    request: &HttpRequest,
    mcp_headers: &HttpHeaders,
) -> Result<HttpReply, ParseFailure> {
    let content_type = request.header("content-type").unwrap_or("");
    let media = content_type.split(';').next().unwrap_or("").trim();
    if !media.eq_ignore_ascii_case("application/json") {
        return Ok(HttpReply::text(
            415,
            "Content-Type must be application/json",
        ));
    }
    let mode = response_mode(request.header("accept"));
    if mode == AcceptMode::Unsupported {
        return Ok(HttpReply::text(
            406,
            "Accept must allow application/json or text/event-stream",
        ));
    }
    let outcome = server.handle_http_post(&request.body, mcp_headers);
    Ok(reply_from_outcome(outcome, mode))
}

fn reply_from_outcome(outcome: HttpOutcome, mode: AcceptMode) -> HttpReply {
    let mut reply = match outcome.body {
        None => HttpReply::empty(outcome.status),
        Some(body) => {
            if outcome.status == 200 && mode == AcceptMode::Sse {
                HttpReply::sse(outcome.status, &body)
            } else {
                HttpReply::json(outcome.status, &body)
            }
        }
    };
    if let Some(session_id) = outcome.mint_session {
        reply = reply.header("Mcp-Session-Id", &session_id);
    }
    reply
}

fn response_mode(accept: Option<&str>) -> AcceptMode {
    let Some(accept) = accept else {
        return AcceptMode::Json;
    };
    let mut json = false;
    let mut sse = false;
    for entry in accept.split(',') {
        let media = entry
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        match media.as_str() {
            "application/json" | "application/*" | "*/*" => json = true,
            "text/event-stream" => sse = true,
            _ => {}
        }
    }
    if json {
        AcceptMode::Json
    } else if sse {
        AcceptMode::Sse
    } else {
        AcceptMode::Unsupported
    }
}

fn origin_allowed(origin: Option<&str>) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    let trimmed = origin.trim();
    let Some(authority) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    else {
        return false;
    };
    if authority.is_empty()
        || authority.contains('/')
        || authority.contains('@')
        || authority.contains(' ')
        || authority.contains('\\')
    {
        return false;
    }
    let host = if let Some(rest) = authority.strip_prefix('[') {
        match rest.split_once(']') {
            Some((host, _)) => format!("[{host}]"),
            None => return false,
        }
    } else {
        authority.split(':').next().unwrap_or("").to_owned()
    };
    matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]" | "::1")
}
