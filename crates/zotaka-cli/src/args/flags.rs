use std::path::PathBuf;

use super::{Options, USAGE};

pub(super) struct RawFlags {
    pub(super) json: bool,
    pub(super) session: Option<String>,
    pub(super) socket: Option<PathBuf>,
    pub(super) ops: Option<String>,
    pub(super) selector: Option<String>,
    pub(super) text: Option<String>,
    pub(super) text_gone: Option<String>,
    pub(super) state: Option<String>,
    pub(super) network_quiet: bool,
    pub(super) annotate: bool,
    pub(super) out: Option<String>,
    pub(super) in_path: Option<String>,
    pub(super) timeout_ms: Option<String>,
    pub(super) since: Option<String>,
    pub(super) extract: Option<String>,
    pub(super) role: Option<String>,
    pub(super) max: Option<String>,
    pub(super) context: Option<String>,
    pub(super) interactive: Option<bool>,
    pub(super) visible: Option<bool>,
    pub(super) compact: Option<bool>,
    pub(super) geometry: Option<bool>,
    pub(super) depth: Option<String>,
    pub(super) scope: Option<String>,
    pub(super) max_tokens: Option<String>,
    pub(super) positional: Vec<String>,
}

impl RawFlags {
    pub(super) fn options(&self) -> Options {
        Options {
            json: self.json,
            socket: self.socket.clone(),
        }
    }
}

pub(super) fn require_no_positional(flags: &RawFlags, command: &str) -> Result<(), String> {
    if flags.positional.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "zotaka: {command} takes no positional arguments\n{USAGE}"
        ))
    }
}
pub(super) fn parse_flags<I: Iterator<Item = String>>(
    mut args: I,
    allow_session: bool,
    allow_ops: bool,
    allowed: &[&str],
) -> Result<RawFlags, String> {
    let mut flags = RawFlags {
        json: false,
        session: None,
        socket: None,
        ops: None,
        selector: None,
        text: None,
        text_gone: None,
        state: None,
        network_quiet: false,
        annotate: false,
        out: None,
        in_path: None,
        timeout_ms: None,
        since: None,
        extract: None,
        role: None,
        max: None,
        context: None,
        interactive: None,
        visible: None,
        compact: None,
        geometry: None,
        depth: None,
        scope: None,
        max_tokens: None,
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
        } else if allowed.contains(&"--network-quiet") && argument == "--network-quiet" {
            flags.network_quiet = true;
        } else if allowed.contains(&"--annotate") && argument == "--annotate" {
            flags.annotate = true;
        } else if let Some((name, inline)) = split_flag(&argument)
            && allowed.contains(&name)
            && is_bool_flag(name)
        {
            let value = match inline {
                Some(value) => parse_bool(name, value)?,
                None => true,
            };
            match name {
                "--interactive" => flags.interactive = Some(value),
                "--visible" => flags.visible = Some(value),
                "--compact" => flags.compact = Some(value),
                "--geometry" => flags.geometry = Some(value),
                _ => return Err(format!("zotaka: unknown flag: {name}\n{USAGE}")),
            }
        } else if let Some((name, value)) = split_flag(&argument)
            && allowed.contains(&name)
        {
            let value = match value {
                Some(value) => value.to_owned(),
                None => args
                    .next()
                    .ok_or_else(|| format!("zotaka: {name} requires a value\n{USAGE}"))?,
            };
            match name {
                "--selector" => flags.selector = Some(value),
                "--text" => flags.text = Some(value),
                "--text-gone" => flags.text_gone = Some(value),
                "--state" => flags.state = Some(value),
                "--timeout-ms" => flags.timeout_ms = Some(value),
                "--since" => flags.since = Some(value),
                "--extract" => flags.extract = Some(value),
                "--role" => flags.role = Some(value),
                "--max" => flags.max = Some(value),
                "--context" => flags.context = Some(value),
                "--out" => flags.out = Some(value),
                "--in" => flags.in_path = Some(value),
                "--depth" => flags.depth = Some(value),
                "--scope" => flags.scope = Some(value),
                "--max-tokens" => flags.max_tokens = Some(value),
                _ => return Err(format!("zotaka: unknown flag: {name}\n{USAGE}")),
            }
        } else if argument.starts_with('-') && argument != "-" {
            return Err(format!("zotaka: unknown flag: {argument}\n{USAGE}"));
        } else {
            flags.positional.push(argument);
        }
    }
    Ok(flags)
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

fn is_bool_flag(name: &str) -> bool {
    matches!(
        name,
        "--interactive" | "--visible" | "--compact" | "--geometry"
    )
}

fn parse_bool(name: &str, value: &str) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("zotaka: {name} must be true or false\n{USAGE}")),
    }
}
