mod args;
mod client;
mod commands;
mod daemon;
mod session_file;

use std::process::ExitCode;

use zotaka_protocol::ProtocolError;

use crate::args::parse;
use crate::commands::{CommandOutput, execute};

fn main() -> ExitCode {
    let invocation = match parse(std::env::args().skip(1)) {
        Ok(invocation) => invocation,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let json = invocation.options.json;
    match execute(invocation) {
        Ok(output) => print_success(output, json),
        Err(error) => print_error(&error, json),
    }
}

fn print_success(output: CommandOutput, json: bool) -> ExitCode {
    if json {
        match serde_json::to_string(&output.json) {
            Ok(encoded) => println!("{encoded}"),
            Err(error) => {
                eprintln!("zotaka: failed to encode output: {error}");
                return ExitCode::from(1);
            }
        }
    } else {
        println!("{}", output.human);
    }
    ExitCode::SUCCESS
}

fn print_error(error: &ProtocolError, json: bool) -> ExitCode {
    if json {
        match serde_json::to_string(error) {
            Ok(encoded) => println!("{encoded}"),
            Err(encode_error) => {
                eprintln!("zotaka: failed to encode error: {encode_error}");
            }
        }
    }
    eprintln!("zotaka: {}: {}", error.code, error.message);
    ExitCode::from(1)
}
