use std::{env, path::Path, process::ExitCode};

const HELP: &str = "\
Usage: groundwork [OPTION]
       groundwork picture <file.png> [--size <width>x<height>]

Commands:
  picture        Draw the sky and save it, without opening a window

Options:
  --size         Size of the picture in pixels [default: 1280x720]
  -h, --help     Print help
  -V, --version  Print version";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        [] | ["-h" | "--help", ..] | ["picture", "-h" | "--help"] => println!("{HELP}"),
        ["-V" | "--version", ..] => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        ["picture", file] if !file.starts_with('-') => return picture(file, 1280, 720),
        ["picture", file, "--size", size] if !file.starts_with('-') => {
            let Some((width, height)) = parse_size(size) else {
                return usage_error(&format!("Not a size: {size}"));
            };
            return picture(file, width, height);
        }
        ["picture", ..] => return usage_error("`picture` takes a file, then an optional --size"),
        [argument, ..] => return usage_error(&format!("Unknown argument: {argument}")),
    }
    ExitCode::SUCCESS
}

fn picture(file: &str, width: u32, height: u32) -> ExitCode {
    let saved = render::draw_picture(width, height).and_then(|picture| {
        tools::save_png(Path::new(file), width, height, &picture.rgba_pixels)?;
        Ok(picture.driver)
    });
    match saved {
        Ok(driver) => {
            println!("Drew {file} with {driver}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn parse_size(size: &str) -> Option<(u32, u32)> {
    let (width, height) = size.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn usage_error(problem: &str) -> ExitCode {
    eprintln!("{problem}\n\n{HELP}");
    ExitCode::from(2)
}
