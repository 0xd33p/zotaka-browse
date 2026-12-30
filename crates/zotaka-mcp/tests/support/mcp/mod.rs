#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::binary;
use http::{drain, wait_for_exit};

pub struct StdioClient {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next_id: i64,
    stderr: Arc<Mutex<Vec<String>>>,
}

impl StdioClient {
    pub fn spawn(socket: &str, extra_args: &[&str], envs: &[(&str, &str)]) -> Self {
        let mut command = Command::new(binary("zotaka-mcp"));
        command
            .arg("--socket")
            .arg(socket)
            .args(extra_args)
            .env_remove("ZOTAKA_SOCKET")
            .env_remove("ZOTAKA_MCP_TOOLS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("spawn zotaka-mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        let stderr_pipe = child.stderr.take().expect("stderr");
        let stderr = drain(stderr_pipe);
        Self {
            child,
            stdin: Some(stdin),
            stdout,
            next_id: 0,
            stderr,
        }
    }

    pub fn send_raw(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{line}").expect("write stdin");
        stdin.flush().expect("flush stdin");
    }

    pub fn read_message(&mut self) -> Value {
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read stdout");
        assert!(
            read > 0,
            "zotaka-mcp closed stdout; stderr: {:?}",
            self.stderr_lines()
        );
        serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("invalid JSON line ({error}): {line}"))
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.send_raw(&serde_json::to_string(&message).expect("encode"));
        let response = self.read_message();
        assert_eq!(response["id"], id, "response id mismatch: {response}");
        response
    }

    pub fn request_without_params(&mut self, method: &str) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        self.send_raw(&serde_json::to_string(&message).expect("encode"));
        let response = self.read_message();
        assert_eq!(response["id"], id, "response id mismatch: {response}");
        response
    }

    pub fn notify(&mut self, method: &str, params: Option<Value>) {
        let message = match params {
            Some(params) => json!({
                "jsonrpc": "2.0",
                "method": method,
                "params": params,
            }),
            None => json!({
                "jsonrpc": "2.0",
                "method": method,
            }),
        };
        self.send_raw(&serde_json::to_string(&message).expect("encode"));
    }

    pub fn initialize(&mut self) -> Value {
        let response = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "test-host", "version": "1.0.0" }
            }),
        );
        self.notify("notifications/initialized", None);
        response["result"].clone()
    }

    pub fn tools_list(&mut self) -> Vec<Value> {
        let response = self.request("tools/list", json!({}));
        assert!(
            response.get("error").is_none(),
            "tools/list failed: {response}"
        );
        response["result"]["tools"]
            .as_array()
            .expect("tools array")
            .clone()
    }

    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
    }

    pub fn tool_result(&mut self, name: &str, arguments: Value) -> Value {
        let response = self.call_tool(name, arguments);
        assert!(
            response.get("error").is_none(),
            "unexpected JSON-RPC error: {response}"
        );
        response["result"].clone()
    }

    pub fn stderr_lines(&self) -> Vec<String> {
        self.stderr
            .lock()
            .map(|lines| lines.clone())
            .unwrap_or_default()
    }

    pub fn kill(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn wait_exit(mut self) -> ExitStatus {
        drop(self.stdin.take());
        wait_for_exit(&mut self.child, Duration::from_secs(5)).expect("zotaka-mcp did not exit")
    }
}

impl Drop for StdioClient {
    fn drop(&mut self) {
        drop(self.stdin.take());
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

mod http;

#[allow(unused_imports)]
pub use http::{HttpResponse, HttpServer};
