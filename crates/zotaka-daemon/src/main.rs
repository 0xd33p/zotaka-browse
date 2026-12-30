use std::path::PathBuf;
use std::process::ExitCode;

use zotaka_daemon::config::{ConfigError, DaemonConfig, apply_argument};
use zotaka_daemon::transport;
use zotaka_protocol::socket::resolve_socket_path;

const USAGE: &str = "usage: zotakad [--socket PATH] [--max-tabs N] [--idle-timeout-ms N] [--memory-max-bytes N] [--disk-max-bytes N] [--upload-max-file-bytes N] [--max-request-body-bytes N] [--warm-spares N] [--pids-max N] [--script-timeout-ms N] [--js-heap-max-bytes N] [--settle-quiet-ms N] [--settle-timeout-ms N] [--wait-timeout-ms N] [--wait-poll-ms N] [--state-dir PATH] [--accept-language VALUE]";

fn main() -> ExitCode {
    match parse_args() {
        Ok((socket_flag, config)) => {
            let socket_path = resolve_socket_path(socket_flag);
            match transport::run(socket_path, config) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("zotakad: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn parse_args() -> Result<(Option<PathBuf>, DaemonConfig), String> {
    let mut args = std::env::args().skip(1);
    let mut socket = None;
    let mut config = DaemonConfig::new();
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--help" | "-h" => return Err(USAGE.to_owned()),
            flag if flag.starts_with("--") => {
                let inline = flag.split_once('=').map(|(_, value)| value.to_owned());
                let name = flag.split('=').next().unwrap_or(flag);
                let value = match inline {
                    Some(value) => Some(value),
                    None => args.next(),
                };
                apply_argument(&mut config, &mut socket, name, value).map_err(config_message)?;
            }
            other => return Err(format!("zotakad: unknown argument: {other}")),
        }
    }
    Ok((socket, config))
}

fn config_message(error: ConfigError) -> String {
    match error {
        ConfigError::UnknownArgument(argument) => {
            format!("zotakad: unknown argument: {argument}\n{USAGE}")
        }
        ConfigError::MissingValue(flag) => {
            format!("zotakad: {flag} requires a value\n{USAGE}")
        }
        ConfigError::InvalidValue(message) => format!("zotakad: {message}\n{USAGE}"),
    }
}
