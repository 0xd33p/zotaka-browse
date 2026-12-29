use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("zotaka-app is not available in this build");
    ExitCode::FAILURE
}
