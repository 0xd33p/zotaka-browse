use std::path::PathBuf;

pub const USAGE: &str = "usage:
  zotaka open <url> [--json] [--session ID] [--socket PATH]
  zotaka snapshot [--json] [--session ID] [--socket PATH]
  zotaka daemon stop [--json] [--socket PATH]";

pub struct Options {
    pub json: bool,
    pub socket: Option<PathBuf>,
}

pub enum Command {
    Open {
        url: String,
        session: Option<String>,
    },
    Snapshot {
        session: Option<String>,
    },
    DaemonStop,
}

pub struct Invocation {
    pub command: Command,
    pub options: Options,
}

struct RawFlags {
    json: bool,
    session: Option<String>,
    socket: Option<PathBuf>,
    positional: Vec<String>,
}

pub fn parse<I: Iterator<Item = String>>(mut args: I) -> Result<Invocation, String> {
    let Some(command) = args.next() else {
        return Err(USAGE.to_owned());
    };
    match command.as_str() {
        "open" => {
            let flags = parse_flags(args, true)?;
            if flags.positional.len() != 1 {
                return Err(format!("zotaka: open requires one URL\n{USAGE}"));
            }
            Ok(Invocation {
                command: Command::Open {
                    url: flags.positional[0].clone(),
                    session: flags.session,
                },
                options: Options {
                    json: flags.json,
                    socket: flags.socket,
                },
            })
        }
        "snapshot" => {
            let flags = parse_flags(args, true)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: snapshot takes no positional arguments\n{USAGE}"
                ));
            }
            Ok(Invocation {
                command: Command::Snapshot {
                    session: flags.session,
                },
                options: Options {
                    json: flags.json,
                    socket: flags.socket,
                },
            })
        }
        "daemon" => {
            let subcommand = args.next();
            if subcommand.as_deref() != Some("stop") {
                return Err(format!(
                    "zotaka: daemon requires the stop subcommand\n{USAGE}"
                ));
            }
            let flags = parse_flags(args, false)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: daemon stop takes no positional arguments\n{USAGE}"
                ));
            }
            Ok(Invocation {
                command: Command::DaemonStop,
                options: Options {
                    json: flags.json,
                    socket: flags.socket,
                },
            })
        }
        "help" | "--help" | "-h" => Err(USAGE.to_owned()),
        other => Err(format!("zotaka: unknown command: {other}\n{USAGE}")),
    }
}

fn parse_flags<I: Iterator<Item = String>>(
    mut args: I,
    allow_session: bool,
) -> Result<RawFlags, String> {
    let mut flags = RawFlags {
        json: false,
        session: None,
        socket: None,
        positional: Vec::new(),
    };
    while let Some(argument) = args.next() {
        if argument == "--json" {
            flags.json = true;
        } else if argument == "--socket" {
            let value = args
                .next()
                .ok_or_else(|| format!("zotaka: --socket requires a path\n{USAGE}"))?;
            flags.socket = Some(PathBuf::from(value));
        } else if let Some(value) = argument.strip_prefix("--socket=") {
            flags.socket = Some(PathBuf::from(value));
        } else if allow_session && argument == "--session" {
            let value = args
                .next()
                .ok_or_else(|| format!("zotaka: --session requires an id\n{USAGE}"))?;
            flags.session = Some(value);
        } else if allow_session && let Some(value) = argument.strip_prefix("--session=") {
            flags.session = Some(value.to_owned());
        } else if argument.starts_with('-') && argument != "-" {
            return Err(format!("zotaka: unknown flag: {argument}\n{USAGE}"));
        } else {
            flags.positional.push(argument);
        }
    }
    Ok(flags)
}
