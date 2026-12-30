use std::{
    env,
    error::Error,
    io::{self, ErrorKind, Write},
    path::Path,
    process::ExitCode,
};

use glam::DVec3;

use render::Camera;
use world::{Appearance, Entity, Viewpoint};

const HELP: &str = "\
Usage: groundwork [OPTION]
       groundwork list <scene.json>
       groundwork open
       groundwork picture <scene.json> <file.png> [--from <viewpoint>]
                          [--position <x,y,z> --look-at <x,y,z>]
                          [--size <width>x<height>]

Commands:
  list           Print the ID, name, shape or model, and position of each entity
  open           Open a window that shows the sky
  picture        Draw a scene and save it, without opening a window

Options:
  --from         Name of the viewpoint to draw from [default: the scene's first]
  --position     Where to draw from instead of a viewpoint, in metres
  --look-at      The point to look at from --position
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
        [] | ["-h" | "--help", ..] | ["list" | "open" | "picture", "-h" | "--help"] => {
            println!("{HELP}")
        }
        ["-V" | "--version", ..] => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        ["list", file] if !file.starts_with('-') => list(file).map_err(Problem::Failed)?,
        ["list", ..] => return Err(Problem::Usage("`list` takes a scene file".into())),
        ["open"] => app::run().map_err(Problem::Failed)?,
        ["open", ..] => return Err(Problem::Usage("`open` takes nothing after it".into())),
        ["picture", scene, file, options @ ..]
            if !scene.starts_with('-') && file.ends_with(".png") =>
        {
            let options = parse_picture_options(options).map_err(Problem::Usage)?;
            picture(scene, file, options).map_err(Problem::Failed)?;
        }
        ["picture", ..] => {
            return Err(Problem::Usage(
                "`picture` takes a scene file, then a .png file to save".into(),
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
    let mut name_width = 0;
    let mut appearance_width = 0;
    for entity in &entities {
        name_width = name_width.max(entity.name.chars().count());
        appearance_width = appearance_width.max(shape_or_model(entity).chars().count());
    }
    let mut stdout = io::stdout().lock();
    for entity in &entities {
        let printed = writeln!(
            stdout,
            "{}  {:name_width$}  {:appearance_width$}  {}",
            entity.id,
            entity.name,
            shape_or_model(entity),
            entity.position
        );
        match printed {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::BrokenPipe => break,
            Err(error) => return Err(format!("Couldn't print the list: {error}").into()),
        }
    }
    Ok(())
}

fn shape_or_model(entity: &Entity) -> &str {
    match &entity.appearance {
        Appearance::Box { .. } => "box",
        Appearance::Model { path } => path,
    }
}

struct PictureOptions<'a> {
    viewpoint_name: Option<&'a str>,
    camera: Option<Camera>,
    size: (u32, u32),
}

fn parse_picture_options<'a>(options: &[&'a str]) -> Result<PictureOptions<'a>, String> {
    let (mut viewpoint_name, mut position, mut look_at) = (None, None, None);
    let mut size = (1280, 720);
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let mut value = || options.next().ok_or(format!("{option} needs a value"));
        match option {
            "--from" => viewpoint_name = Some(*value()?),
            "--position" => position = Some(parse_point(value()?)?),
            "--look-at" => look_at = Some(parse_point(value()?)?),
            "--size" => size = parse_size(value()?)?,
            _ => return Err(format!("Unknown argument: {option}")),
        }
    }
    let camera = match (viewpoint_name, position, look_at) {
        (_, None, None) => None,
        (None, Some(position), Some(look_at)) => Some(Camera { position, look_at }),
        _ => return Err("Give either --from, or both --position and --look-at".into()),
    };
    Ok(PictureOptions {
        viewpoint_name,
        camera,
        size,
    })
}

fn parse_point(point: &str) -> Result<DVec3, String> {
    let numbers: Result<Vec<f64>, _> = point
        .split(',')
        .map(|number| number.trim().parse())
        .collect();
    numbers
        .ok()
        .and_then(|numbers| <[f64; 3]>::try_from(numbers).ok())
        .map(DVec3::from)
        .filter(|point| point.is_finite())
        .ok_or(format!("Not a point like 0,2,10: {point}"))
}

fn parse_size(size: &str) -> Result<(u32, u32), String> {
    size.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or(format!("Not a size: {size}"))
}

fn picture(scene_file: &str, file: &str, options: PictureOptions) -> Result<(), Box<dyn Error>> {
    let scene = world::read_scene(Path::new(scene_file))?;
    let camera = match options.camera {
        Some(camera) => camera,
        None => {
            let viewpoint = find_viewpoint(&scene.viewpoints, options.viewpoint_name)?;
            Camera {
                position: viewpoint.position,
                look_at: viewpoint.look_at,
            }
        }
    };
    for entity in &scene.entities {
        if let Appearance::Model { path } = &entity.appearance {
            eprintln!(
                "Skipped {}: models like {path} can't be drawn yet",
                entity.name
            );
        }
    }
    let (width, height) = options.size;
    let picture = render::draw_picture(&scene.entities, &camera, width, height)?;
    tools::save_png(Path::new(file), width, height, &picture.rgba_pixels)?;
    println!("Drew {file} with {}", picture.driver);
    Ok(())
}

fn find_viewpoint<'a>(
    viewpoints: &'a [Viewpoint],
    name: Option<&str>,
) -> Result<&'a Viewpoint, String> {
    let Some(first) = viewpoints.first() else {
        return Err("The scene has no viewpoints. Give --position and --look-at instead".into());
    };
    let Some(name) = name else {
        return Ok(first);
    };
    viewpoints
        .iter()
        .find(|viewpoint| viewpoint.name == name)
        .ok_or_else(|| {
            let names: Vec<&str> = viewpoints
                .iter()
                .map(|viewpoint| viewpoint.name.as_str())
                .collect();
            format!(
                "The scene has no viewpoint `{name}`. It has: {}",
                names.join(", ")
            )
        })
}
