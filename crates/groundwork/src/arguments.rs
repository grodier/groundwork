use std::path::PathBuf;

use clap::{
    Args, Parser, Subcommand,
    builder::{PossibleValuesParser, TypedValueParser},
};
use glam::DVec3;
use world::Shape;

const WINDOW_CONTROLS: &str = "\
In the window:
  Mouse     Look around, stopping at straight up and down
  W A S D   Fly forward, left, back, right
  E, Q      Fly up, down
  Shift     Hold to fly at 50 metres a second instead of 5
  Escape    Free the mouse, which is taken as the window opens
  Click     Take the mouse back
  Cmd+Q     Quit, on a Mac. The close button quits on any computer, once the
            mouse is free";

const ADD_NOTES: &str = "\
Everything else in the scene stays as it is, though spacing typed by hand is
lost. Prints `Added`, then the new entity as `groundwork list` shows it, with its
ID first. If anything is wrong, the file isn't touched. Commands run at the same
time take turns, so every new entity lasts and gets its own ID.

Lengths are in metres. X grows to the east, Y upwards and Z to the south. To
place it next to something, read that entity's position and size in the scene
file.

For example:
  groundwork add town.json box --position 3,0,-2
  groundwork add town.json box --position -4,0,1 --size 3,1,1 --color '#3f6fb5' \\
    --name 'blue box'";

const REMOVE_NOTES: &str = "\
Everything else in the scene stays as it is, though spacing typed by hand is
lost. Prints the removed entity as `groundwork list` showed it. If anything is
wrong, the file isn't touched. Commands run at the same time take turns.

For example:
  groundwork remove town.json 'blue box'
  groundwork remove town.json k3v9x2m7q4t8w1zc";

const ROTATION_HELP: &str = "\
Which way it faces, in degrees, such as 0,90,0 for east. Unrotated, its front \
faces south. TURN moves the front to the east, then TILT moves it down, then \
ROLL leans the top to the west. TILT and ROLL go by the entity's own sides, \
which TURN has already moved";

const CHANGE_NOTES: &str = "\
Give one option or more, but not both --position and --by. Each except --by
replaces the value the entity has. The scene file shows its current size,
rotation and color, and is fine to read.

Everything else in the scene stays as it is, though spacing typed by hand is
lost. Prints the entity as `groundwork list` shows it. If anything is wrong, the
file isn't touched. Commands run at the same time take turns, so every change
lasts.

Lengths are in metres. X grows to the east, Y upwards and Z to the south.

For example:
  groundwork change town.json 'red crate' --by 0,5,0 --size 2,2,2
  groundwork change town.json k3v9x2m7q4t8w1zc --color '#c8553d'";

/// Look at scenes and change them. Each is an area of the game, with everything in it, saved in one file
#[derive(Debug, Parser)]
#[command(version)]
pub struct Arguments {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, PartialEq, Subcommand)]
pub enum Command {
    /// Print the ID, name, shape or model, and position of each entity in a scene
    List {
        /// Scene file to read
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
    },
    /// Add an entity to a scene, and save the file
    #[command(after_help = ADD_NOTES)]
    Add {
        /// Scene file to add to
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
        /// What the entity looks like
        #[arg(value_parser = shape_parser())]
        shape: Shape,
        #[command(flatten)]
        options: AddOptions,
    },
    /// Change one entity in a scene, and save the file
    #[command(after_help = CHANGE_NOTES)]
    Change {
        /// Scene file to change
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
        /// The entity's ID or name. If entities share the name, use the ID. `groundwork list` shows
        /// both
        #[arg(value_name = "ENTITY")]
        id_or_name: String,
        #[command(flatten)]
        options: ChangeOptions,
    },
    /// Remove one entity from a scene, and save the file
    #[command(after_help = REMOVE_NOTES)]
    Remove {
        /// Scene file to remove it from
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
        /// The entity's ID or name. If entities share the name, use the ID. `groundwork list` shows
        /// both
        #[arg(value_name = "ENTITY")]
        id_or_name: String,
    },
    /// Fly around a scene in a window, until you close it
    #[command(after_help = WINDOW_CONTROLS)]
    Open {
        /// Scene file to open
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
        #[command(flatten)]
        view: ViewOptions,
    },
    /// Draw a scene and save it as a picture, without opening a window
    Picture(PictureArguments),
    /// Time how long a scene takes to draw, without opening a window. Draws 10 frames to warm up,
    /// then times 300
    Bench {
        /// Scene file to draw
        #[arg(value_name = "SCENE")]
        scene_file: PathBuf,
        #[command(flatten)]
        view: ViewOptions,
        /// Size to draw in pixels [default: the main display's size, or 1280x720 without a display]
        #[arg(long, value_name = "WIDTHxHEIGHT", value_parser = parse_pixel_size)]
        size: Option<(u32, u32)>,
    },
}

#[derive(Debug, PartialEq, Args)]
pub struct AddOptions {
    /// Where to put the centre of its base, such as -3,0,1
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true
    )]
    pub position: DVec3,
    #[arg(
        long,
        value_name = "TILT,TURN,ROLL",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true,
        help = ROTATION_HELP
    )]
    pub rotation: Option<DVec3>,
    /// Its size before it's rotated. Width is along X, height along Y and depth along Z
    #[arg(
        long,
        value_name = "WIDTH,HEIGHT,DEPTH",
        value_parser = parse_shape_size,
        allow_hyphen_values = true,
        default_value = "1,1,1"
    )]
    pub size: DVec3,
    /// Its color, in quotes, such as '#3f6fb5'
    #[arg(
        long,
        value_name = "#RRGGBB",
        value_parser = world::parse_srgb_color,
        default_value = "#cccccc"
    )]
    pub color: [u8; 3],
    /// Its name. Other entities may share it [default: the shape, with a number if that name is
    /// taken, such as `box 2`]
    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Debug, Default, PartialEq, Args)]
#[group(required = true, multiple = true)]
pub struct ChangeOptions {
    /// Where to put it: the centre of a shape's base, or a model's own origin, such as -3,0,1
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true,
        conflicts_with = "offset"
    )]
    pub position: Option<DVec3>,
    /// How far to move it from where it is, such as 0,5,0 for 5 metres up
    #[arg(
        long = "by",
        value_name = "X,Y,Z",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true
    )]
    pub offset: Option<DVec3>,
    #[arg(
        long,
        value_name = "TILT,TURN,ROLL",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true,
        help = ROTATION_HELP
    )]
    pub rotation: Option<DVec3>,
    /// A shape's new size before it's rotated, such as 2,1,0.5. Width is along X, height along Y
    /// and depth along Z. A model has no size to change
    #[arg(
        long,
        value_name = "WIDTH,HEIGHT,DEPTH",
        value_parser = parse_shape_size,
        allow_hyphen_values = true
    )]
    pub size: Option<DVec3>,
    /// A shape's new color, in quotes, such as '#5a8f4e'. A model has no color to change
    #[arg(long, value_name = "#RRGGBB", value_parser = world::parse_srgb_color)]
    pub color: Option<[u8; 3]>,
    /// Its new name. Other entities may share it. The ID never changes
    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Debug, PartialEq, Args)]
pub struct ViewOptions {
    /// Name of the viewpoint to look from [default: the scene's first]
    #[arg(long = "from", value_name = "VIEWPOINT")]
    pub viewpoint_name: Option<String>,
    /// How many boxes to add, to make the scene harder to draw. Each is a metre wide and moves by
    /// itself, in view from the scene's first viewpoint
    #[arg(
        long = "add-shapes",
        value_name = "COUNT",
        default_value_t = 0,
        allow_negative_numbers = true
    )]
    pub added_shape_count: u32,
}

#[derive(Debug, PartialEq, Args)]
pub struct PictureArguments {
    /// Scene file to draw
    #[arg(value_name = "SCENE")]
    pub scene_file: PathBuf,
    /// Where to save the picture. The name must end in .png
    #[arg(value_name = "FILE.png", value_parser = parse_png_path)]
    pub file: PathBuf,
    /// Name of the viewpoint to draw from [default: the scene's first]
    #[arg(long = "from", value_name = "VIEWPOINT", conflicts_with_all = ["position", "look_at"])]
    pub viewpoint_name: Option<String>,
    /// Point to draw from instead of a viewpoint, in metres, such as -3,2,10. Needs --look-at
    /// [default: the viewpoint's]
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true,
        requires = "look_at"
    )]
    pub position: Option<DVec3>,
    /// Point to look at, in metres, such as 0,1,0. Needs --position [default: the viewpoint's]
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_three_numbers,
        allow_hyphen_values = true,
        requires = "position"
    )]
    pub look_at: Option<DVec3>,
    /// Size to draw in pixels
    #[arg(
        long,
        value_name = "WIDTHxHEIGHT",
        value_parser = parse_pixel_size,
        default_value = "1280x720"
    )]
    pub size: (u32, u32),
}

fn shape_parser() -> impl TypedValueParser<Value = Shape> {
    PossibleValuesParser::new(Shape::ALL.map(Shape::name)).try_map(|name| {
        Shape::ALL
            .into_iter()
            .find(|shape| shape.name() == name)
            .ok_or("there's no such shape")
    })
}

fn parse_png_path(path: &str) -> Result<PathBuf, &'static str> {
    if path.ends_with(".png") {
        Ok(path.into())
    } else {
        Err("the name must end in .png")
    }
}

fn parse_three_numbers(text: &str) -> Result<DVec3, &'static str> {
    let numbers: Result<Vec<f64>, _> = text
        .split(',')
        .map(|number| number.trim().parse())
        .collect();
    numbers
        .ok()
        .and_then(|numbers| <[f64; 3]>::try_from(numbers).ok())
        .map(DVec3::from)
        .filter(|numbers| numbers.is_finite())
        .ok_or("give three numbers, such as 0,2,10")
}

fn parse_shape_size(text: &str) -> Result<DVec3, &'static str> {
    parse_three_numbers(text)
        .ok()
        .filter(|size| size.min_element() > 0.0)
        .ok_or("give a width, a height and a depth above zero, such as 2,1,0.5")
}

fn parse_pixel_size(size: &str) -> Result<(u32, u32), &'static str> {
    size.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or("give a width and a height, such as 1280x720")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Option<Command> {
        Arguments::try_parse_from([&["groundwork"], arguments].concat())
            .unwrap()
            .command
    }

    #[test]
    fn understands_list() {
        assert_eq!(
            parse(&["list", "a.json"]),
            Some(Command::List {
                scene_file: "a.json".into()
            })
        );
    }

    #[test]
    fn understands_add() {
        for (options, expected) in [
            (
                &["--position", "-3,0,1.5"][..],
                AddOptions {
                    position: DVec3::new(-3.0, 0.0, 1.5),
                    rotation: None,
                    size: DVec3::ONE,
                    color: [0xcc, 0xcc, 0xcc],
                    name: None,
                },
            ),
            (
                &[
                    "--position",
                    "1,2,3",
                    "--rotation",
                    "-20,45,0",
                    "--size",
                    "2,1,0.5",
                    "--color",
                    "#5A8f4e",
                    "--name",
                    "blue crate",
                ],
                AddOptions {
                    position: DVec3::new(1.0, 2.0, 3.0),
                    rotation: Some(DVec3::new(-20.0, 45.0, 0.0)),
                    size: DVec3::new(2.0, 1.0, 0.5),
                    color: [0x5a, 0x8f, 0x4e],
                    name: Some("blue crate".into()),
                },
            ),
        ] {
            assert_eq!(
                parse(&[&["add", "a.json", "box"], options].concat()),
                Some(Command::Add {
                    scene_file: "a.json".into(),
                    shape: Shape::Box,
                    options: expected,
                })
            );
        }
    }

    #[test]
    fn understands_remove() {
        assert_eq!(
            parse(&["remove", "a.json", "red crate"]),
            Some(Command::Remove {
                scene_file: "a.json".into(),
                id_or_name: "red crate".into(),
            })
        );
    }

    #[test]
    fn understands_change() {
        for (options, expected) in [
            (
                &["--position", "-3,0,1.5"][..],
                ChangeOptions {
                    position: Some(DVec3::new(-3.0, 0.0, 1.5)),
                    ..Default::default()
                },
            ),
            (
                &[
                    "--by",
                    "-1,5,0",
                    "--rotation",
                    "-20,45,0",
                    "--size",
                    "2,1,0.5",
                    "--color",
                    "#5A8f4e",
                    "--name",
                    "blue crate",
                ],
                ChangeOptions {
                    position: None,
                    offset: Some(DVec3::new(-1.0, 5.0, 0.0)),
                    rotation: Some(DVec3::new(-20.0, 45.0, 0.0)),
                    size: Some(DVec3::new(2.0, 1.0, 0.5)),
                    color: Some([0x5a, 0x8f, 0x4e]),
                    name: Some("blue crate".into()),
                },
            ),
        ] {
            assert_eq!(
                parse(&[&["change", "a.json", "red crate"], options].concat()),
                Some(Command::Change {
                    scene_file: "a.json".into(),
                    id_or_name: "red crate".into(),
                    options: expected,
                })
            );
        }
    }

    #[test]
    fn understands_open() {
        assert_eq!(
            parse(&["open", "a.json"]),
            Some(Command::Open {
                scene_file: "a.json".into(),
                view: ViewOptions {
                    viewpoint_name: None,
                    added_shape_count: 0,
                },
            })
        );
        assert_eq!(
            parse(&["open", "a.json", "--from", "hill", "--add-shapes", "10000"]),
            Some(Command::Open {
                scene_file: "a.json".into(),
                view: ViewOptions {
                    viewpoint_name: Some("hill".into()),
                    added_shape_count: 10000,
                },
            })
        );
    }

    #[test]
    fn understands_picture() {
        let with_defaults = || PictureArguments {
            scene_file: "a.json".into(),
            file: "a.png".into(),
            viewpoint_name: None,
            position: None,
            look_at: None,
            size: (1280, 720),
        };
        for (options, expected) in [
            (&[][..], with_defaults()),
            (
                &["--from", "hill", "--size", "64x36"],
                PictureArguments {
                    viewpoint_name: Some("hill".into()),
                    size: (64, 36),
                    ..with_defaults()
                },
            ),
            (
                &["--position", "-3,0,0", "--look-at", "-1.5, 2, -10"],
                PictureArguments {
                    position: Some(DVec3::new(-3.0, 0.0, 0.0)),
                    look_at: Some(DVec3::new(-1.5, 2.0, -10.0)),
                    ..with_defaults()
                },
            ),
        ] {
            assert_eq!(
                parse(&[&["picture", "a.json", "a.png"], options].concat()),
                Some(Command::Picture(expected))
            );
        }
    }

    #[test]
    fn understands_bench() {
        assert_eq!(
            parse(&["bench", "a.json"]),
            Some(Command::Bench {
                scene_file: "a.json".into(),
                view: ViewOptions {
                    viewpoint_name: None,
                    added_shape_count: 0,
                },
                size: None,
            })
        );
        let options = ["--from", "hill", "--size", "1920x1080", "--add-shapes", "5"];
        assert_eq!(
            parse(&[&["bench", "a.json"], &options[..]].concat()),
            Some(Command::Bench {
                scene_file: "a.json".into(),
                view: ViewOptions {
                    viewpoint_name: Some("hill".into()),
                    added_shape_count: 5,
                },
                size: Some((1920, 1080)),
            })
        );
    }
}
