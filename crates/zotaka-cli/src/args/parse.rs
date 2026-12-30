use super::flags::{parse_flags, require_no_positional};
use super::{Command, Invocation, SnapshotFlags, USAGE};

pub fn parse<I: Iterator<Item = String>>(mut args: I) -> Result<Invocation, String> {
    let Some(command) = args.next() else {
        return Err(USAGE.to_owned());
    };
    match command.as_str() {
        "open" => {
            let flags = parse_flags(args, true, false, &[])?;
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
            let flags = parse_flags(
                args,
                true,
                false,
                &[
                    "--interactive",
                    "--visible",
                    "--compact",
                    "--depth",
                    "--scope",
                    "--geometry",
                    "--max-tokens",
                ],
            )?;
            require_no_positional(&flags, "snapshot")?;
            let options = flags.options();
            Ok(Invocation {
                command: Command::Snapshot {
                    session: flags.session,
                    flags: SnapshotFlags {
                        interactive: flags.interactive,
                        visible: flags.visible,
                        compact: flags.compact,
                        depth: flags.depth,
                        scope: flags.scope,
                        geometry: flags.geometry,
                        max_tokens: flags.max_tokens,
                    },
                },
                options,
            })
        }
        "act" => {
            let flags = parse_flags(args, true, true, &[])?;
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
        "wait" => {
            let flags = parse_flags(
                args,
                true,
                false,
                &[
                    "--selector",
                    "--text",
                    "--text-gone",
                    "--state",
                    "--network-quiet",
                    "--timeout-ms",
                ],
            )?;
            require_no_positional(&flags, "wait")?;
            let options = flags.options();
            Ok(Invocation {
                command: Command::Wait {
                    selector: flags.selector,
                    text: flags.text,
                    text_gone: flags.text_gone,
                    state: flags.state,
                    network_quiet: flags.network_quiet,
                    timeout_ms: flags.timeout_ms,
                    session: flags.session,
                },
                options,
            })
        }
        "observe" => {
            let flags = parse_flags(args, true, false, &["--since"])?;
            require_no_positional(&flags, "observe")?;
            let options = flags.options();
            Ok(Invocation {
                command: Command::Observe {
                    since: flags.since,
                    session: flags.session,
                },
                options,
            })
        }
        "read" => {
            let flags = parse_flags(args, true, false, &["--extract"])?;
            require_no_positional(&flags, "read")?;
            let options = flags.options();
            Ok(Invocation {
                command: Command::Read {
                    extract: flags.extract,
                    session: flags.session,
                },
                options,
            })
        }
        "find" => {
            let flags = parse_flags(args, true, false, &["--role", "--max", "--context"])?;
            if flags.positional.len() > 1 {
                return Err(format!(
                    "zotaka: find takes at most one positional query\n{USAGE}"
                ));
            }
            let options = flags.options();
            Ok(Invocation {
                command: Command::Find {
                    query: flags.positional.first().cloned(),
                    role: flags.role,
                    max: flags.max,
                    context: flags.context,
                    session: flags.session,
                },
                options,
            })
        }
        "screenshot" => {
            let flags = parse_flags(args, true, false, &["--annotate", "--out"])?;
            require_no_positional(&flags, "screenshot")?;
            let options = flags.options();
            Ok(Invocation {
                command: Command::Screenshot {
                    annotate: flags.annotate,
                    out: flags.out,
                    session: flags.session,
                },
                options,
            })
        }
        "console" | "network" | "download" | "cookies" | "storage" => {
            let flags = parse_flags(args, true, false, &[])?;
            require_no_positional(&flags, &command)?;
            let options = flags.options();
            let session = flags.session;
            let command = match command.as_str() {
                "console" => Command::Console { session },
                "network" => Command::Network { session },
                "download" => Command::Download { session },
                "cookies" => Command::Cookies { session },
                _ => Command::Storage { session },
            };
            Ok(Invocation { command, options })
        }
        "state" => {
            let subcommand = args.next();
            match subcommand.as_deref() {
                Some("export") => {
                    let flags = parse_flags(args, true, false, &["--out"])?;
                    require_no_positional(&flags, "state export")?;
                    let options = flags.options();
                    Ok(Invocation {
                        command: Command::StateExport {
                            out: flags.out,
                            session: flags.session,
                        },
                        options,
                    })
                }
                Some("import") => {
                    let flags = parse_flags(args, true, false, &["--in"])?;
                    let options = flags.options();
                    let path = match (flags.in_path, flags.positional.len()) {
                        (Some(path), 0) => path,
                        (None, 1) => flags.positional[0].clone(),
                        _ => {
                            return Err(format!(
                                "zotaka: state import requires a state file path\n{USAGE}"
                            ));
                        }
                    };
                    Ok(Invocation {
                        command: Command::StateImport {
                            path,
                            session: flags.session,
                        },
                        options,
                    })
                }
                _ => Err(format!(
                    "zotaka: state requires the export or import subcommand\n{USAGE}"
                )),
            }
        }
        "daemon" => {
            let subcommand = args.next();
            if subcommand.as_deref() != Some("stop") {
                return Err(format!(
                    "zotaka: daemon requires the stop subcommand\n{USAGE}"
                ));
            }
            let flags = parse_flags(args, false, false, &[])?;
            require_no_positional(&flags, "daemon stop")?;
            Ok(Invocation {
                command: Command::DaemonStop,
                options: flags.options(),
            })
        }
        "help" | "--help" | "-h" => Err(USAGE.to_owned()),
        other => Err(format!("zotaka: unknown command: {other}\n{USAGE}")),
    }
}
