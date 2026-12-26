use std::{env, process::ExitCode};

const HELP: &str = "\
Usage: groundwork [OPTION]

Options:
  -h, --help     Print help
  -V, --version  Print version";

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        None | Some("-h" | "--help") => println!("{HELP}"),
        Some("-V" | "--version") => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        Some(argument) => {
            eprintln!("Unknown argument: {argument}\n\n{HELP}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
