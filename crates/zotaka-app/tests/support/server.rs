use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

pub struct FixtureServer {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl FixtureServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
        let address = listener.local_addr().expect("fixture address");
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            for stream in listener.incoming() {
                if flag.load(Ordering::SeqCst) {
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

const APP_PAGE: &str = r#"<!doctype html>
<html><head><title>Watch Fixture</title>
<style>
body { margin: 0; background-color: #f5f1e8; color: #1d2433; }
#card { margin: 40px; padding: 24px; background-color: #ffffff; border: 2px solid #335577; width: 360px; }
.title { font-size: 28px; color: #112244; }
button { display: block; margin-top: 16px; padding: 10px 18px; background-color: #2266cc; color: #ffffff; border: 1px solid #113355; font-size: 18px; }
</style></head>
<body><div id="card">
<h1 class="title">Watch Fixture</h1>
<button id="go">Run Action</button>
<p id="status">idle</p>
</div>
<script>
document.getElementById('go').addEventListener('click', function () {
  document.getElementById('status').textContent = 'changed';
});
</script>
</body></html>"#;

const NEXT_PAGE: &str = r#"<!doctype html>
<html><head><title>Second Page</title>
<style>
body { margin: 0; background-color: #e8f1f5; }
</style></head>
<body><p>arrived</p></body></html>"#;

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    loop {
        let mut header = String::new();
        let read = reader.read_line(&mut header)?;
        if read == 0 || header == "\r\n" || header == "\n" {
            break;
        }
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .split('?')
        .next()
        .unwrap_or("/");
    let (status, body) = match path {
        "/app.html" => ("200 OK", APP_PAGE),
        "/next.html" => ("200 OK", NEXT_PAGE),
        _ => ("404 Not Found", "not found"),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}
