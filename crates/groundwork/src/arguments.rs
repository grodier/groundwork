use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use glam::DVec3;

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

/// Look at scenes. Each is an area of the game, with everything in it, saved in one file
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
