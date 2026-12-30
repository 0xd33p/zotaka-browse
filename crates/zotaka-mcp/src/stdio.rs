use std::io::{self, BufRead, Write};

use crate::jsonrpc;
use crate::mcp::{ConnState, Server};

pub fn serve(server: &Server) {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut state = ConnState::default();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(response) = server.handle_stdio_line(trimmed, &mut state) else {
            continue;
        };
        let encoded = jsonrpc::encode_line(&response);
        let mut out = stdout.lock();
        if writeln!(out, "{encoded}")
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
    }
}
