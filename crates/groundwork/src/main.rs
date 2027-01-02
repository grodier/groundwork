mod bench;

use std::{
    env,
    error::Error,
    io::{self, ErrorKind, Write},
    path::Path,
    process::ExitCode,
    time::Instant,
};

use glam::DVec3;

use render::Camera;
use tools::StressTestShapes;
use world::{Appearance, Entity, Scene, Viewpoint};

const HELP: &str = "\
Usage: groundwork [OPTION]
       groundwork list <scene.json>
       groundwork open <scene.json> [--from <viewpoint>] [--add-shapes <count>]
       groundwork picture <scene.json> <file.png> [--from <viewpoint>]
                          [--position <x,y,z> --look-at <x,y,z>]
                          [--size <width>x<height>]
       groundwork bench <scene.json> [--from <viewpoint>]
                        [--size <width>x<height>] [--add-shapes <count>]

Commands:
  list           Print the ID, name, shape or model, and position of each entity
  open           Fly around a scene in a window
  picture        Draw a scene and save it, without opening a window
  bench          Time how long a scene takes to draw, without opening a window.
                 Draws 10 frames to warm up, then times 300

In the window:
  Mouse          Look around, stopping at straight up and down
  W A S D        Fly forward, left, back, right
  E, Q           Fly up, down
  Shift          Fly at 50 metres a second instead of 5
  Escape         Free the mouse, which is taken as the window opens
  Click          Take the mouse back
  Cmd+Q          Quit, on a Mac. The close button quits on any computer, once
                 the mouse is free

Options:
  --from         Viewpoint to start or draw from [default: the scene's first]
  --position     Where to draw from instead of a viewpoint, in metres
  --look-at      The point to look at from --position
  --size         Size to draw in pixels [default: 1280x720 for `picture`, and the
                 main display's size for `bench`, or 1280x720 without a display]
  --add-shapes   Boxes to add for a harder test. Each is a metre wide and moves
                 by itself, in view from the scene's first viewpoint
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
        [] | ["-h" | "--help", ..] | ["list" | "open" | "picture" | "bench", "-h" | "--help"] => {
            println!("{HELP}")
        }
        ["-V" | "--version", ..] => println!("groundwork {}", env!("CARGO_PKG_VERSION")),
        ["list", file] if !file.starts_with('-') => list(file).map_err(Problem::Failed)?,
        ["list", ..] => return Err(Problem::Usage("`list` takes a scene file".into())),
        ["open", scene, options @ ..] if !scene.starts_with('-') => {
            let options = parse_open_options(options).map_err(Problem::Usage)?;
            open(scene, options).map_err(Problem::Failed)?;
        }
        ["open", ..] => return Err(Problem::Usage("`open` takes a scene file".into())),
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
        ["bench", scene, options @ ..] if !scene.starts_with('-') => {
            let options = parse_bench_options(options).map_err(Problem::Usage)?;
            bench(scene, options).map_err(Problem::Failed)?;
        }
        ["bench", ..] => return Err(Problem::Usage("`bench` takes a scene file".into())),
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

struct OpenOptions<'a> {
    viewpoint_name: Option<&'a str>,
    added_shape_count: u32,
}

fn parse_open_options<'a>(options: &[&'a str]) -> Result<OpenOptions<'a>, String> {
    let (mut viewpoint_name, mut added_shape_count) = (None, 0);
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let mut value = || options.next().ok_or(format!("{option} needs a value"));
        match option {
            "--from" => viewpoint_name = Some(*value()?),
            "--add-shapes" => added_shape_count = parse_shape_count(value()?)?,
            _ => return Err(format!("Unknown argument: {option}")),
        }
    }
    Ok(OpenOptions {
        viewpoint_name,
        added_shape_count,
    })
}

fn parse_shape_count(count: &str) -> Result<u32, String> {
    count
        .parse()
        .map_err(|_| format!("Not a number of shapes: {count}"))
}

fn open(scene_file: &str, options: OpenOptions) -> Result<(), Box<dyn Error>> {
    let mut scene = world::read_scene(Path::new(scene_file))?;
    let (camera, stress_test_shapes) = set_up_view(
        &mut scene,
        options.viewpoint_name,
        options.added_shape_count,
    )?;
    warn_about_models(&scene.entities);
    warn_about_debug_build();
    app::run(&mut scene.entities, &stress_test_shapes, camera)
}

fn set_up_view(
    scene: &mut Scene,
    viewpoint_name: Option<&str>,
    added_shape_count: u32,
) -> Result<(Camera, StressTestShapes), Box<dyn Error>> {
    let advice = "Add one to the file";
    let viewpoint = find_viewpoint(&scene.viewpoints, viewpoint_name, advice)?;
    let camera = Camera::looking_at(viewpoint.position, viewpoint.look_at)?;
    let stress_test_shapes = StressTestShapes::add_to(
        &mut scene.entities,
        added_shape_count,
        &scene.viewpoints[0],
        render::VERTICAL_FIELD_OF_VIEW_RADIANS.into(),
    );
    Ok((camera, stress_test_shapes))
}

struct PictureOptions<'a> {
    viewpoint_name: Option<&'a str>,
    position_and_look_at: Option<(DVec3, DVec3)>,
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
    let position_and_look_at = match (viewpoint_name, position, look_at) {
        (_, None, None) => None,
        (None, Some(position), Some(look_at)) => Some((position, look_at)),
        _ => return Err("Give either --from, or both --position and --look-at".into()),
    };
    Ok(PictureOptions {
        viewpoint_name,
        position_and_look_at,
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
    let (position, look_at) = match options.position_and_look_at {
        Some(given) => given,
        None => {
            let advice = "Give --position and --look-at instead";
            let viewpoint = find_viewpoint(&scene.viewpoints, options.viewpoint_name, advice)?;
            (viewpoint.position, viewpoint.look_at)
        }
    };
    let camera = Camera::looking_at(position, look_at)?;
    warn_about_models(&scene.entities);
    let (width, height) = options.size;
    let picture = render::draw_picture(&scene.entities, &camera, width, height)?;
    tools::save_png(Path::new(file), width, height, &picture.rgba_pixels)?;
    println!("Drew {file} with {}", picture.driver);
    Ok(())
}

struct BenchOptions<'a> {
    viewpoint_name: Option<&'a str>,
    size: Option<(u32, u32)>,
    added_shape_count: u32,
}

fn parse_bench_options<'a>(options: &[&'a str]) -> Result<BenchOptions<'a>, String> {
    let (mut viewpoint_name, mut size, mut added_shape_count) = (None, None, 0);
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let mut value = || options.next().ok_or(format!("{option} needs a value"));
        match option {
            "--from" => viewpoint_name = Some(*value()?),
            "--size" => size = Some(parse_size(value()?)?),
            "--add-shapes" => added_shape_count = parse_shape_count(value()?)?,
            _ => return Err(format!("Unknown argument: {option}")),
        }
    }
    Ok(BenchOptions {
        viewpoint_name,
        size,
        added_shape_count,
    })
}

fn bench(scene_file: &str, options: BenchOptions) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let mut scene = world::read_scene(Path::new(scene_file))?;
    let load_time = start.elapsed();
    let (camera, stress_test_shapes) = set_up_view(
        &mut scene,
        options.viewpoint_name,
        options.added_shape_count,
    )?;
    warn_about_models(&scene.entities);
    warn_about_debug_build();
    let (width, height) = options
        .size
        .or_else(app::main_display_size)
        .unwrap_or((1280, 720));
    let (driver, frames) = bench::time_frames(
        &mut scene.entities,
        &stress_test_shapes,
        &camera,
        width,
        height,
    )?;
    println!(
        "Drew {} frames of {width}x{height} with {driver}",
        frames.len()
    );
    print!("{}", bench::table(&frames));
    println!(
        "Loading the file took {}",
        tools::format_time(Some(load_time))
    );
    Ok(())
}

fn warn_about_debug_build() {
    if cfg!(debug_assertions) {
        eprintln!("Debug build: these times are too high");
    }
}

fn warn_about_models(entities: &[Entity]) {
    for entity in entities {
        if let Appearance::Model { path } = &entity.appearance {
            eprintln!(
                "Skipped {}: models like {path} can't be drawn yet",
                entity.name
            );
        }
    }
}

fn find_viewpoint<'a>(
    viewpoints: &'a [Viewpoint],
    name: Option<&str>,
    advice_without_any: &str,
) -> Result<&'a Viewpoint, String> {
    let Some(first) = viewpoints.first() else {
        return Err(format!("The scene has no viewpoints. {advice_without_any}"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stress_test_shapes_stay_at_the_first_viewpoint_wherever_you_start() {
        let start_from = |viewpoint_name| {
            let mut scene = world::read_scene(Path::new("tests/boxes.json")).unwrap();
            let (camera, _) = set_up_view(&mut scene, viewpoint_name, 10).unwrap();
            (camera.position, scene.entities)
        };
        let (front, shapes_from_front) = start_from(None);
        let (above, shapes_from_above) = start_from(Some("above"));
        assert_ne!(front, above);
        assert_eq!(shapes_from_front, shapes_from_above);
    }
}
