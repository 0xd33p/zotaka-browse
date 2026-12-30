use std::env;
use std::path::PathBuf;

use zotaka_protocol::socket::resolve_socket_path;

use crate::mcp::Config;
use crate::tools::{self, ToolName};

pub const USAGE: &str = "usage:
  zotaka-mcp [--socket PATH] [--session ID] [--tools TOOL,TOOL] [--http HOST:PORT] [--help]

Transports:
  default            JSON-RPC over stdio (newline-delimited messages; logs on stderr)
  --http HOST:PORT   Streamable HTTP on loopback host, endpoint /mcp

Session selection:
  --session ID       browser Session used when no HTTP X-Zotaka-Session header is sent
  otherwise the last opened Session (<socket dir>/last-session) is used
  HTTP: X-Zotaka-Session header per request overrides --session and last-session

Tools:
  --tools LIST       comma-separated subset of browser_snapshot, browser_act,
                     browser_wait, browser_read, browser_screenshot, browser_find
                     (default: all 6)
  ZOTAKA_MCP_TOOLS   environment default for --tools

Other:
  --socket PATH      daemon Unix socket (default: $ZOTAKA_SOCKET or $XDG_RUNTIME_DIR/zotaka/zotakad.sock)
  --help             print this help

Protocol versions: 2025-11-25 handshake (also 2025-06-18, 2025-03-26) and 2026-07-28.";

pub enum Parsed {
    Run(Config),
    Help,
}

pub fn parse<I: Iterator<Item = String>>(mut args: I) -> Result<Parsed, String> {
    let mut socket: Option<PathBuf> = None;
    let mut session: Option<String> = None;
    let mut http: Option<String> = None;
    let mut tools_flag: Option<String> = None;
    while let Some(argument) = args.next() {
        if argument == "--help" || argument == "-h" {
            return Ok(Parsed::Help);
        }
        let Some((name, inline)) = split_flag(&argument) else {
            if argument.starts_with('-') {
                return Err(format!("zotaka-mcp: unknown argument: {argument}\n{USAGE}"));
            }
            return Err(format!(
                "zotaka-mcp: unexpected positional argument: {argument}\n{USAGE}"
            ));
        };
        match name {
            "--socket" => {
                socket = Some(PathBuf::from(value_or_next(name, inline, &mut args)?));
            }
            "--session" => {
                let value = value_or_next(name, inline, &mut args)?;
                if value.trim().is_empty() {
                    return Err(format!("zotaka-mcp: --session requires an id\n{USAGE}"));
                }
                session = Some(value);
            }
            "--http" => {
                let value = value_or_next(name, inline, &mut args)?;
                http = Some(validate_http(&value)?);
            }
            "--tools" => {
                tools_flag = Some(value_or_next(name, inline, &mut args)?);
            }
            other => {
                return Err(format!("zotaka-mcp: unknown argument: {other}\n{USAGE}"));
            }
        }
    }
    let selector = match tools_flag.or_else(environment_selector) {
        Some(raw) => tools::parse_selector(&raw)
            .map_err(|message| format!("zotaka-mcp: {message}\n{USAGE}"))?,
        None => ToolName::ALL.to_vec(),
    };
    Ok(Parsed::Run(Config {
        socket_path: resolve_socket_path(socket),
        session,
        tools: selector,
        http,
    }))
}

fn environment_selector() -> Option<String> {
    env::var("ZOTAKA_MCP_TOOLS")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn split_flag(argument: &str) -> Option<(&str, Option<&str>)> {
    if !argument.starts_with("--") {
        return None;
    }
    match argument.split_once('=') {
        Some((name, value)) => Some((name, Some(value))),
        None => Some((argument, None)),
    }
}

fn value_or_next(
    name: &str,
    inline: Option<&str>,
    args: &mut impl Iterator<Item = String>,
) -> Result<String, String> {
    match inline {
        Some(value) => Ok(value.to_owned()),
        None => args
            .next()
            .ok_or_else(|| format!("zotaka-mcp: {name} requires a value\n{USAGE}")),
    }
}

fn validate_http(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    let (host, port) = if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else {
            return Err(format!("zotaka-mcp: --http requires HOST:PORT\n{USAGE}"));
        };
        let Some(port) = after.strip_prefix(':') else {
            return Err(format!("zotaka-mcp: --http requires HOST:PORT\n{USAGE}"));
        };
        (format!("[{host}]"), port)
    } else {
        let Some((host, port)) = trimmed.rsplit_once(':') else {
            return Err(format!("zotaka-mcp: --http requires HOST:PORT\n{USAGE}"));
        };
        (host.to_owned(), port)
    };
    let port: u16 = port
        .parse()
        .map_err(|_| format!("zotaka-mcp: --http requires a valid port\n{USAGE}"))?;
    if !matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]") {
        return Err(format!(
            "zotaka-mcp: --http must bind a loopback address (127.0.0.1, localhost, or ::1)\n{USAGE}"
        ));
    }
    Ok(format!("{host}:{port}"))
}
