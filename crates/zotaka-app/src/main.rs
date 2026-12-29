use std::process::ExitCode;

use zotaka_app::args::{self, usage};
use zotaka_app::ui::ZotakaApp;
use zotaka_app::{APP_ID, native_options};

fn main() -> ExitCode {
    let parsed = match args::parse(std::env::args().skip(1)) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("zotaka-app: {message}");
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
    };
    if parsed.help {
        println!("{}", usage());
        return ExitCode::SUCCESS;
    }
    let options = native_options();
    let result = eframe::run_native(
        APP_ID,
        options,
        Box::new(move |context| Ok(Box::new(ZotakaApp::new(context, parsed)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("zotaka-app: {error}");
            ExitCode::from(1)
        }
    }
}
