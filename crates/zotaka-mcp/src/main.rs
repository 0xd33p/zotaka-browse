mod args;
mod client;
mod http;
mod jsonrpc;
mod mcp;
mod session;
mod stdio;
mod tools;

use std::process::ExitCode;

use crate::args::{Parsed, USAGE};
use crate::mcp::Server;

fn main() -> ExitCode {
    let config = match args::parse(std::env::args().skip(1)) {
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Run(config)) => config,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let server = Server::new(config);
    match server.config().http.clone() {
        Some(address) => match http::serve(&server, &address) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("zotaka-mcp: {message}");
                ExitCode::from(1)
            }
        },
        None => {
            stdio::serve(&server);
            ExitCode::SUCCESS
        }
    }
}
