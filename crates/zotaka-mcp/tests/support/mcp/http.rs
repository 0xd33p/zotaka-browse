#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::binary;

pub struct HttpServer {
    child: Child,
    addr: SocketAddr,
    stdout: Arc<Mutex<Vec<String>>>,
    stderr: Arc<Mutex<Vec<String>>>,
}

impl HttpServer {
    pub fn spawn(socket: &str, extra_args: &[&str]) -> Self {
        let mut command = Command::new(binary("zotaka-mcp"));
        command
            .arg("--socket")
            .arg(socket)
            .args(extra_args)
            .arg("--http")
            .arg("127.0.0.1:0")
            .env_remove("ZOTAKA_SOCKET")
            .env_remove("ZOTAKA_MCP_TOOLS")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("spawn zotaka-mcp http");
        let stderr = drain(child.stderr.take().expect("stderr"));
        let stdout = drain(child.stdout.take().expect("stdout"));
        let deadline = Instant::now() + Duration::from_secs(5);
        let addr = loop {
            if let Some(addr) = listening_address(&stderr) {
                break addr;
            }
            if let Ok(Some(status)) = child.try_wait() {
                panic!(
                    "zotaka-mcp exited early with {status}; stderr: {:?}",
                    lines(&stderr)
                );
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "zotaka-mcp did not report listening address: {:?}",
                    lines(&stderr)
                );
            }
            thread::sleep(Duration::from_millis(10));
        };
        Self {
            child,
            addr,
            stdout,
            stderr,
        }
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }

    pub fn post_json(&self, headers: &[(&str, &str)], body: &Value) -> HttpResponse {
        self.post_raw(headers, &serde_json::to_string(body).expect("encode"))
    }

    pub fn post_raw(&self, headers: &[(&str, &str)], body: &str) -> HttpResponse {
        let has = |name: &str| {
            headers
                .iter()
                .any(|(header, _)| header.eq_ignore_ascii_case(name))
        };
        let mut all: Vec<(&str, &str)> = Vec::new();
        if !has("Content-Type") {
            all.push(("Content-Type", "application/json"));
        }
        if !has("Accept") {
            all.push(("Accept", "application/json, text/event-stream"));
        }
        all.extend_from_slice(headers);
        self.request("POST", "/mcp", &all, Some(body))
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> HttpResponse {
        let mut stream = TcpStream::connect(self.addr).expect("connect http mcp");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {}\r\n", self.addr);
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        let body = body.unwrap_or("");
        if !body.is_empty() || method == "POST" {
            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).expect("write head");
        stream.write_all(body.as_bytes()).expect("write body");
        stream.flush().expect("flush");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read response");
        parse_response(&raw)
    }

    pub fn signal(&self, signal: i32) {
        unsafe {
            libc::kill(self.child.id() as libc::pid_t, signal);
        }
    }

    pub fn wait_for_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
        wait_for_exit(&mut self.child, timeout)
    }

    pub fn stdout_lines(&self) -> Vec<String> {
        lines(&self.stdout)
    }

    pub fn stderr_lines(&self) -> Vec<String> {
        lines(&self.stderr)
    }
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("response is not JSON ({error}): {}", self.body))
    }
}

fn parse_response(raw: &[u8]) -> HttpResponse {
    let text = String::from_utf8_lossy(raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("malformed HTTP response: {text}"));
    let mut lines = head.lines();
    let status_line = lines.next().expect("status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse()
        .expect("numeric status");
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    HttpResponse {
        status,
        headers,
        body: body.to_owned(),
    }
}

pub(super) fn drain<R: Read + Send + 'static>(pipe: R) -> Arc<Mutex<Vec<String>>> {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    thread::spawn(move || {
        let reader = BufReader::new(pipe);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            if let Ok(mut guard) = sink.lock() {
                guard.push(line);
            }
        }
    });
    lines
}

fn lines(source: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    source.lock().map(|lines| lines.clone()).unwrap_or_default()
}

fn listening_address(stderr: &Arc<Mutex<Vec<String>>>) -> Option<SocketAddr> {
    for line in lines(stderr) {
        let Some(rest) = line.split("listening on http://").nth(1) else {
            continue;
        };
        let authority = rest.split('/').next().unwrap_or("");
        if let Ok(addr) = authority.parse::<SocketAddr>() {
            return Some(addr);
        }
    }
    None
}

pub(super) fn wait_for_exit(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    }
}
