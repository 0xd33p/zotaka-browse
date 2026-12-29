use std::path::PathBuf;

pub const USAGE: &str = "usage:
  zotaka open <url> [--json] [--session ID] [--socket PATH]
  zotaka snapshot [--json] [--session ID] [--socket PATH]
  zotaka act '<json>' [--json] [--session ID] [--socket PATH]
  zotaka cookies [--json] [--session ID] [--socket PATH]
  zotaka storage [--json] [--session ID] [--socket PATH]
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
    Act {
        ops: String,
        session: Option<String>,
    },
    Cookies {
        session: Option<String>,
    },
    Storage {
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
    ops: Option<String>,
    positional: Vec<String>,
}

impl RawFlags {
    fn options(&self) -> Options {
        Options {
            json: self.json,
            socket: self.socket.clone(),
        }
    }
}

pub fn parse<I: Iterator<Item = String>>(mut args: I) -> Result<Invocation, String> {
    let Some(command) = args.next() else {
        return Err(USAGE.to_owned());
    };
    match command.as_str() {
        "open" => {
            let flags = parse_flags(args, true, false)?;
            if flags.positional.len() != 1 {
                return Err(format!("zotaka: open requires one URL\n{USAGE}"));
            }
            let options = flags.options();
            Ok(Invocation {
                command: Command::Open {
                    url: flags.positional[0].clone(),
                    session: flags.session,
                },
                options,
            })
        }
        "snapshot" => {
            let flags = parse_flags(args, true, false)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: snapshot takes no positional arguments\n{USAGE}"
                ));
            }
            let options = flags.options();
            Ok(Invocation {
                command: Command::Snapshot {
                    session: flags.session,
                },
                options,
            })
        }
        "act" => {
            let flags = parse_flags(args, true, true)?;
            let options = flags.options();
            let ops = match (flags.ops, flags.positional.len()) {
                (Some(ops), 0) => ops,
                (Some(_), _) => {
                    return Err(format!(
                        "zotaka: act takes either --ops or one positional JSON batch\n{USAGE}"
                    ));
                }
                (None, 1) => flags.positional[0].clone(),
                (None, 0) => {
                    return Err(format!(
                        "zotaka: act requires a JSON batch of operations\n{USAGE}"
                    ));
                }
                (None, _) => {
                    return Err(format!(
                        "zotaka: act takes one JSON batch of operations\n{USAGE}"
                    ));
                }
            };
            Ok(Invocation {
                command: Command::Act {
                    ops,
                    session: flags.session,
                },
                options,
            })
        }
        "cookies" => {
            let flags = parse_flags(args, true, false)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: cookies takes no positional arguments\n{USAGE}"
                ));
            }
            let options = flags.options();
            Ok(Invocation {
                command: Command::Cookies {
                    session: flags.session,
                },
                options,
            })
        }
        "storage" => {
            let flags = parse_flags(args, true, false)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: storage takes no positional arguments\n{USAGE}"
                ));
            }
            let options = flags.options();
            Ok(Invocation {
                command: Command::Storage {
                    session: flags.session,
                },
                options,
            })
        }
        "daemon" => {
            let subcommand = args.next();
            if subcommand.as_deref() != Some("stop") {
                return Err(format!(
                    "zotaka: daemon requires the stop subcommand\n{USAGE}"
                ));
            }
            let flags = parse_flags(args, false, false)?;
            if !flags.positional.is_empty() {
                return Err(format!(
                    "zotaka: daemon stop takes no positional arguments\n{USAGE}"
                ));
            }
            Ok(Invocation {
                command: Command::DaemonStop,
                options: flags.options(),
            })
        }
        "help" | "--help" | "-h" => Err(USAGE.to_owned()),
        other => Err(format!("zotaka: unknown command: {other}\n{USAGE}")),
    }
}

fn parse_flags<I: Iterator<Item = String>>(
    mut args: I,
    allow_session: bool,
    allow_ops: bool,
) -> Result<RawFlags, String> {
    let mut flags = RawFlags {
        json: false,
        session: None,
        socket: None,
        ops: None,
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
        } else if allow_ops && argument == "--ops" {
            let value = args
                .next()
                .ok_or_else(|| format!("zotaka: --ops requires JSON\n{USAGE}"))?;
            flags.ops = Some(value);
        } else if allow_ops && let Some(value) = argument.strip_prefix("--ops=") {
            flags.ops = Some(value.to_owned());
        } else if argument.starts_with('-') && argument != "-" {
            return Err(format!("zotaka: unknown flag: {argument}\n{USAGE}"));
        } else {
            flags.positional.push(argument);
        }
    }
    Ok(flags)
}
