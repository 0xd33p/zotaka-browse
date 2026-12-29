use std::path::PathBuf;
use std::process::ExitCode;

use zotaka_daemon::transport;
use zotaka_protocol::socket::resolve_socket_path;

fn main() -> ExitCode {
    match parse_args() {
        Ok(socket_flag) => {
            let socket_path = resolve_socket_path(socket_flag);
            match transport::run(socket_path) {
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

fn parse_args() -> Result<Option<PathBuf>, String> {
    let mut args = std::env::args().skip(1);
    let mut socket = None;
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--socket" => {
                let value = args
                    .next()
                    .ok_or_else(|| "zotakad: --socket requires a path".to_owned())?;
                socket = Some(PathBuf::from(value));
            }
            "--help" | "-h" => {
                return Err("usage: zotakad [--socket PATH]".to_owned());
            }
            other => {
                return Err(format!("zotakad: unknown argument: {other}"));
            }
        }
    }
    Ok(socket)
}
