use std::path::PathBuf;

use zotaka_protocol::socket::resolve_socket_path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppArgs {
    pub socket: Option<PathBuf>,
    pub session: Option<String>,
    pub help: bool,
}

pub fn parse<I>(arguments: I) -> Result<AppArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut args = AppArgs::default();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next() {
        match argument.as_str() {
            "--help" | "-h" => args.help = true,
            "--socket" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--socket requires a path".to_owned())?;
                args.socket = Some(PathBuf::from(value));
            }
            "--session" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--session requires a session id".to_owned())?;
                args.session = Some(value);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

pub fn socket_path(args: &AppArgs) -> PathBuf {
    resolve_socket_path(args.socket.clone())
}

pub fn usage() -> &'static str {
    "Usage: zotaka-app [--socket PATH] [--session ID]\n\nWatch a Zotaka Session through the Daemon socket.\n\nOptions:\n  --socket PATH   Daemon socket path (default: $ZOTAKA_SOCKET or $XDG_RUNTIME_DIR/zotaka/zotakad.sock)\n  --session ID    Preselect and open a Session when the app starts\n  --help          Show this help"
}
