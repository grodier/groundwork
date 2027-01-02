mod arguments;
mod bench;

use std::{
    error::Error,
    io::{self, ErrorKind, Write},
    path::Path,
    process::ExitCode,
    time::Instant,
};

use clap::{CommandFactory, Parser};

use arguments::{AddOptions, Arguments, ChangeOptions, Command, PictureArguments, ViewOptions};
use render::Camera;
use tools::StressTestShapes;
use world::{
    Appearance, EditError, Entity, EntityChange, NewEntity, NewPosition, Scene, Shape, Viewpoint,
};

fn main() -> ExitCode {
    match run(Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Arguments) -> Result<(), Box<dyn Error>> {
    match arguments.command {
        None => Ok(Arguments::command().print_help()?),
        Some(Command::List { scene_file }) => list(&scene_file),
        Some(Command::Add {
            scene_file,
            shape,
            options,
        }) => add(&scene_file, shape, options),
        Some(Command::Change {
            scene_file,
            id_or_name,
            options,
        }) => change(&scene_file, &id_or_name, options),
        Some(Command::Remove {
            scene_file,
            id_or_name,
        }) => remove(&scene_file, &id_or_name),
        Some(Command::Open { scene_file, view }) => open(&scene_file, &view),
        Some(Command::Picture(arguments)) => picture(&arguments),
        Some(Command::Bench {
            scene_file,
            view,
            size,
        }) => bench(&scene_file, &view, size),
    }
}

fn list(scene_file: &Path) -> Result<(), Box<dyn Error>> {
    let entities = world::read_scene(scene_file)?.entities;
    print_unless_closed(&table(&entities))
        .map_err(|error| format!("Couldn't print the list: {error}").into())
}

fn print_unless_closed(text: &str) -> io::Result<()> {
    match io::stdout().write_all(text.as_bytes()) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        printed => printed,
    }
}

fn table(entities: &[Entity]) -> String {
    let mut name_width = 0;
    let mut appearance_width = 0;
    for entity in entities {
        name_width = name_width.max(entity.name.chars().count());
        appearance_width = appearance_width.max(shape_or_model(entity).chars().count());
    }
    entities
        .iter()
        .map(|entity| {
            format!(
                "{}  {:name_width$}  {:appearance_width$}  {}\n",
                entity.id,
                entity.name,
                shape_or_model(entity),
                entity.position
            )
        })
        .collect()
}

fn shape_or_model(entity: &Entity) -> &str {
    match &entity.appearance {
        Appearance::Box { .. } => Shape::Box.name(),
        Appearance::Model { path } => path,
    }
}

fn add(scene_file: &Path, shape: Shape, options: AddOptions) -> Result<(), Box<dyn Error>> {
    let new = NewEntity {
        name: options.name,
        shape,
        position: options.position,
        rotation_degrees: options.rotation,
        size: options.size,
        srgb_color: options.color,
    };
    let entity = world::add_entity(scene_file, &new).map_err(|error| explain(error, scene_file))?;
    print_saved_edit("Added", entity)
}

fn remove(scene_file: &Path, id_or_name: &str) -> Result<(), Box<dyn Error>> {
    let entity =
        world::remove_entity(scene_file, id_or_name).map_err(|error| explain(error, scene_file))?;
    print_saved_edit("Removed", entity)
}

fn change(
    scene_file: &Path,
    id_or_name: &str,
    options: ChangeOptions,
) -> Result<(), Box<dyn Error>> {
    let change = EntityChange {
        position: options
            .position
            .map(NewPosition::At)
            .or(options.offset.map(NewPosition::MovedBy)),
        rotation_degrees: options.rotation,
        size: options.size,
        srgb_color: options.color,
        name: options.name,
    };
    let entity = world::change_entity(scene_file, id_or_name, &change)
        .map_err(|error| explain(error, scene_file))?;
    print_saved_edit("Changed", entity)
}

fn print_saved_edit(verb: &str, entity: Entity) -> Result<(), Box<dyn Error>> {
    print_unless_closed(&format!("{verb} {}", table(&[entity]))).map_err(|error| {
        format!("The change was saved, so don't repeat it. Couldn't print it: {error}").into()
    })
}

fn explain(error: EditError, scene_file: &Path) -> String {
    match error {
        EditError::NoSuchEntity { id_or_name } => format!(
            "{} has no entity `{id_or_name}`. `groundwork list` shows them all",
            scene_file.display()
        ),
        EditError::SharedName(entities) => format!(
            "{} entities are called `{}`. Use an ID:\n{}",
            entities.len(),
            entities[0].name,
            table(&entities).trim_end()
        ),
        EditError::ModelHasNoSizeOrColor { name } => {
            format!("`{name}` is a model, so it has no size or color to change")
        }
        EditError::File(problem) => problem,
    }
}

fn open(scene_file: &Path, view: &ViewOptions) -> Result<(), Box<dyn Error>> {
    let mut scene = world::read_scene(scene_file)?;
    let (camera, stress_test_shapes) = set_up_view(&mut scene, view)?;
    warn_about_models(&scene.entities);
    warn_about_debug_build();
    app::run(&mut scene.entities, &stress_test_shapes, camera)
}

fn set_up_view(
    scene: &mut Scene,
    view: &ViewOptions,
) -> Result<(Camera, StressTestShapes), Box<dyn Error>> {
    let advice = "Add one to the file";
    let viewpoint = find_viewpoint(&scene.viewpoints, view.viewpoint_name.as_deref(), advice)?;
    let camera = Camera::looking_at(viewpoint.position, viewpoint.look_at)?;
    let stress_test_shapes = StressTestShapes::add_to(
        &mut scene.entities,
        view.added_shape_count,
        &scene.viewpoints[0],
        render::VERTICAL_FIELD_OF_VIEW_RADIANS.into(),
    );
    Ok((camera, stress_test_shapes))
}

fn picture(arguments: &PictureArguments) -> Result<(), Box<dyn Error>> {
    let scene = world::read_scene(&arguments.scene_file)?;
    let (position, look_at) = match arguments.position.zip(arguments.look_at) {
        Some(given) => given,
        None => {
            let advice = "Give --position and --look-at instead";
            let viewpoint = find_viewpoint(
                &scene.viewpoints,
                arguments.viewpoint_name.as_deref(),
                advice,
            )?;
            (viewpoint.position, viewpoint.look_at)
        }
    };
    let camera = Camera::looking_at(position, look_at)?;
    warn_about_models(&scene.entities);
    let (width, height) = arguments.size;
    let picture = render::draw_picture(&scene.entities, &camera, width, height)?;
    tools::save_png(&arguments.file, width, height, &picture.rgba_pixels)?;
    println!("Drew {} with {}", arguments.file.display(), picture.driver);
    Ok(())
}

fn bench(
    scene_file: &Path,
    view: &ViewOptions,
    size: Option<(u32, u32)>,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let mut scene = world::read_scene(scene_file)?;
    let load_time = start.elapsed();
    let (camera, stress_test_shapes) = set_up_view(&mut scene, view)?;
    warn_about_models(&scene.entities);
    warn_about_debug_build();
    let (width, height) = size.or_else(app::main_display_size).unwrap_or((1280, 720));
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
        let start_from = |viewpoint_name: Option<&str>| {
            let mut scene = world::read_scene(Path::new("tests/boxes.json")).unwrap();
            let view = ViewOptions {
                viewpoint_name: viewpoint_name.map(str::to_owned),
                added_shape_count: 10,
            };
            let (camera, _) = set_up_view(&mut scene, &view).unwrap();
            (camera.position, scene.entities)
        };
        let (front, shapes_from_front) = start_from(None);
        let (above, shapes_from_above) = start_from(Some("above"));
        assert_ne!(front, above);
        assert_eq!(shapes_from_front, shapes_from_above);
    }
}
