use std::path::PathBuf;

pub const USAGE: &str = "usage:
  zotaka open <url> [--json] [--session ID] [--socket PATH]
  zotaka snapshot [--interactive] [--visible] [--compact] [--depth N] [--scope REF] [--geometry] [--max-tokens N] [--json] [--session ID] [--socket PATH]
  zotaka act '<json>' [--json] [--session ID] [--socket PATH]
  zotaka wait (--selector CSS | --text TEXT | --text-gone TEXT | --state EXPR | --network-quiet) [--timeout-ms N] [--json] [--session ID] [--socket PATH]
  zotaka observe --since REV [--json] [--session ID] [--socket PATH]
  zotaka read [--extract markdown|text] [--json] [--session ID] [--socket PATH]
  zotaka find [<query>] [--role ROLE] [--max N] [--context N] [--json] [--session ID] [--socket PATH]
  zotaka screenshot [--annotate] [--out PATH] [--json] [--session ID] [--socket PATH]
  zotaka console [--json] [--session ID] [--socket PATH]
  zotaka network [--json] [--session ID] [--socket PATH]
  zotaka download [--json] [--session ID] [--socket PATH]
  zotaka cookies [--json] [--session ID] [--socket PATH]
  zotaka storage [--json] [--session ID] [--socket PATH]
  zotaka state export [--out PATH] [--json] [--session ID] [--socket PATH]
  zotaka state import (PATH | --in PATH) [--json] [--session ID] [--socket PATH]
  zotaka daemon stop [--json] [--socket PATH]";

pub struct Options {
    pub json: bool,
    pub socket: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct SnapshotFlags {
    pub interactive: Option<bool>,
    pub visible: Option<bool>,
    pub compact: Option<bool>,
    pub depth: Option<String>,
    pub scope: Option<String>,
    pub geometry: Option<bool>,
    pub max_tokens: Option<String>,
}

pub enum Command {
    Open {
        url: String,
        session: Option<String>,
    },
    Snapshot {
        session: Option<String>,
        flags: SnapshotFlags,
    },
    Act {
        ops: String,
        session: Option<String>,
    },
    Wait {
        selector: Option<String>,
        text: Option<String>,
        text_gone: Option<String>,
        state: Option<String>,
        network_quiet: bool,
        timeout_ms: Option<String>,
        session: Option<String>,
    },
    Observe {
        since: Option<String>,
        session: Option<String>,
    },
    Read {
        extract: Option<String>,
        session: Option<String>,
    },
    Find {
        query: Option<String>,
        role: Option<String>,
        max: Option<String>,
        context: Option<String>,
        session: Option<String>,
    },
    Screenshot {
        annotate: bool,
        out: Option<String>,
        session: Option<String>,
    },
    Console {
        session: Option<String>,
    },
    Network {
        session: Option<String>,
    },
    Download {
        session: Option<String>,
    },
    Cookies {
        session: Option<String>,
    },
    Storage {
        session: Option<String>,
    },
    StateExport {
        out: Option<String>,
        session: Option<String>,
    },
    StateImport {
        path: String,
        session: Option<String>,
    },
    DaemonStop,
}

pub struct Invocation {
    pub command: Command,
    pub options: Options,
}
mod flags;
mod parse;

pub use parse::parse;
