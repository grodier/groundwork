use std::{env, process::ExitCode};

const HELP: &str = "\
Usage: groundwork [OPTION]

Options:
  -h, --help     Print help
  -V, --version  Print version";

fn main() -> ExitCode {
    let Some(argument) = env::args_os().nth(1) else {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    };
    match argument.to_str() {
        Some("-h" | "--help") => println!("{HELP}"),
        Some("-V" | "--version") => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        _ => {
            eprintln!("Unknown argument: {}\n\n{HELP}", argument.display());
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
