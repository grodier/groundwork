use std::{env, error::Error, path::Path, process::ExitCode};

use world::Form;

const HELP: &str = "\
Usage: groundwork [OPTION]
       groundwork list <scene.json>
       groundwork picture <file.png> [--size <width>x<height>]

Commands:
  list           Print the ID, name, shape or model, and position of each entity
  picture        Draw the sky and save it, without opening a window

Options:
  --size         Size of the picture in pixels [default: 1280x720]
  -h, --help     Print help
  -V, --version  Print version";

enum Problem {
    Usage(String),
    Failed(Box<dyn Error>),
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Problem::Usage(message)) => {
            eprintln!("{message}\n\n{HELP}");
            ExitCode::from(2)
        }
        Err(Problem::Failed(error)) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<(), Problem> {
    match arguments {
        [] | ["-h" | "--help", ..] | ["list" | "picture", "-h" | "--help"] => println!("{HELP}"),
        ["-V" | "--version", ..] => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        ["list", file] if !file.starts_with('-') => list(file).map_err(Problem::Failed)?,
        ["list", ..] => return Err(Problem::Usage("`list` takes a scene file".into())),
        ["picture", file] if !file.starts_with('-') => {
            picture(file, 1280, 720).map_err(Problem::Failed)?;
        }
        ["picture", file, "--size", size] if !file.starts_with('-') => {
            let Some((width, height)) = parse_size(size) else {
                return Err(Problem::Usage(format!("Not a size: {size}")));
            };
            picture(file, width, height).map_err(Problem::Failed)?;
        }
        ["picture", ..] => {
            return Err(Problem::Usage(
                "`picture` takes a file, then an optional --size".into(),
            ));
        }
        [argument, ..] => {
            return Err(Problem::Usage(format!("Unknown argument: {argument}")));
        }
    }
    Ok(())
}

fn list(file: &str) -> Result<(), Box<dyn Error>> {
    let entities = world::read_scene(Path::new(file))?.entities;
    let rows: Vec<[String; 4]> = entities
        .into_iter()
        .map(|entity| {
            let form = match entity.form {
                Form::Box { .. } => "box".to_owned(),
                Form::Model(path) => path,
            };
            [entity.id, entity.name, form, entity.position.to_string()]
        })
        .collect();
    let width = |column: usize| {
        let widths = rows.iter().map(|row| row[column].chars().count());
        widths.max().unwrap_or(0)
    };
    let (name_width, form_width) = (width(1), width(2));
    for [id, name, form, position] in &rows {
        println!("{id}  {name:name_width$}  {form:form_width$}  {position}");
    }
    Ok(())
}

fn picture(file: &str, width: u32, height: u32) -> Result<(), Box<dyn Error>> {
    let picture = render::draw_picture(width, height)?;
    tools::save_png(Path::new(file), width, height, &picture.rgba_pixels)?;
    println!("Drew {file} with {}", picture.driver);
    Ok(())
}

fn parse_size(size: &str) -> Option<(u32, u32)> {
    let (width, height) = size.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}
