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
        scene: PathBuf,
    },
    /// Fly around a scene in a window, until you close it
    #[command(after_help = WINDOW_CONTROLS)]
    Open {
        /// Scene file to open
        scene: PathBuf,
        #[command(flatten)]
        view: ViewOptions,
    },
    /// Draw a scene and save it as a picture, without opening a window
    Picture(PictureArguments),
    /// Time how long a scene takes to draw, without opening a window. Draws 10 frames to warm up,
    /// then times 300
    Bench {
        /// Scene file to draw
        scene: PathBuf,
        #[command(flatten)]
        view: ViewOptions,
        /// Size to draw in pixels [default: the main display's size, or 1280x720 without a display]
        #[arg(long, value_name = "WIDTHxHEIGHT", value_parser = parse_size)]
        size: Option<(u32, u32)>,
    },
}

#[derive(Debug, PartialEq, Args)]
pub struct ViewOptions {
    /// Name of the viewpoint to start from [default: the scene's first]
    #[arg(long, value_name = "VIEWPOINT")]
    pub from: Option<String>,
    /// How many boxes to add, to make the scene harder to draw. Each is a metre wide and moves by
    /// itself, in view from the scene's first viewpoint
    #[arg(long, value_name = "COUNT", default_value_t = 0)]
    pub add_shapes: u32,
}

#[derive(Debug, PartialEq, Args)]
pub struct PictureArguments {
    /// Scene file to draw
    pub scene: PathBuf,
    /// Where to save the picture. The name must end in .png
    #[arg(value_name = "FILE.png", value_parser = parse_png_path)]
    pub file: PathBuf,
    /// Name of the viewpoint to draw from [default: the scene's first]
    #[arg(long, value_name = "VIEWPOINT", conflicts_with_all = ["position", "look_at"])]
    pub from: Option<String>,
    /// Point to draw from instead of a viewpoint, in metres, such as -3,2,10. Needs --look-at
    /// [default: the viewpoint's]
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_point,
        allow_hyphen_values = true,
        requires = "look_at"
    )]
    pub position: Option<DVec3>,
    /// Point to look at, in metres, such as 0,1,0. Needs --position [default: the viewpoint's]
    #[arg(
        long,
        value_name = "X,Y,Z",
        value_parser = parse_point,
        allow_hyphen_values = true,
        requires = "position"
    )]
    pub look_at: Option<DVec3>,
    /// Size to draw in pixels
    #[arg(long, value_name = "WIDTHxHEIGHT", value_parser = parse_size, default_value = "1280x720")]
    pub size: (u32, u32),
}

fn parse_png_path(path: &str) -> Result<PathBuf, &'static str> {
    if path.ends_with(".png") {
        Ok(path.into())
    } else {
        Err("the name must end in .png")
    }
}

fn parse_point(point: &str) -> Result<DVec3, &'static str> {
    let numbers: Result<Vec<f64>, _> = point
        .split(',')
        .map(|number| number.trim().parse())
        .collect();
    numbers
        .ok()
        .and_then(|numbers| <[f64; 3]>::try_from(numbers).ok())
        .map(DVec3::from)
        .filter(|point| point.is_finite())
        .ok_or("give three numbers, such as 0,2,10")
}

fn parse_size(size: &str) -> Result<(u32, u32), &'static str> {
    size.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or("give a width and a height, such as 1280x720")
}

#[cfg(test)]
mod tests {
    use clap::error::ErrorKind;

    use super::*;

    fn parse(arguments: &[&str]) -> Result<Command, ErrorKind> {
        Arguments::try_parse_from([&["groundwork"], arguments].concat())
            .map(|arguments| arguments.command.unwrap())
            .map_err(|error| error.kind())
    }

    #[test]
    fn understands_list() {
        assert_eq!(
            parse(&["list", "a.json"]),
            Ok(Command::List {
                scene: "a.json".into()
            })
        );
    }

    #[test]
    fn understands_open() {
        assert_eq!(
            parse(&["open", "a.json"]),
            Ok(Command::Open {
                scene: "a.json".into(),
                view: ViewOptions {
                    from: None,
                    add_shapes: 0,
                },
            })
        );
        assert_eq!(
            parse(&["open", "a.json", "--from", "hill", "--add-shapes", "10000"]),
            Ok(Command::Open {
                scene: "a.json".into(),
                view: ViewOptions {
                    from: Some("hill".into()),
                    add_shapes: 10000,
                },
            })
        );
    }

    #[test]
    fn understands_picture() {
        let with_defaults = || PictureArguments {
            scene: "a.json".into(),
            file: "a.png".into(),
            from: None,
            position: None,
            look_at: None,
            size: (1280, 720),
        };
        for (options, expected) in [
            (&[][..], with_defaults()),
            (
                &["--from", "hill", "--size", "64x36"],
                PictureArguments {
                    from: Some("hill".into()),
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
                Ok(Command::Picture(expected))
            );
        }
    }

    #[test]
    fn understands_bench() {
        assert_eq!(
            parse(&["bench", "a.json"]),
            Ok(Command::Bench {
                scene: "a.json".into(),
                view: ViewOptions {
                    from: None,
                    add_shapes: 0,
                },
                size: None,
            })
        );
        let options = ["--from", "hill", "--size", "1920x1080", "--add-shapes", "5"];
        assert_eq!(
            parse(&[&["bench", "a.json"], &options[..]].concat()),
            Ok(Command::Bench {
                scene: "a.json".into(),
                view: ViewOptions {
                    from: Some("hill".into()),
                    add_shapes: 5,
                },
                size: Some((1920, 1080)),
            })
        );
    }

    #[test]
    fn rejects_what_it_cannot_understand() {
        use ErrorKind::*;
        for (arguments, problem) in [
            (&["fly"][..], InvalidSubcommand),
            (&["list"], MissingRequiredArgument),
            (&["list", "--all"], UnknownArgument),
            (&["list", "a.json", "b.json"], UnknownArgument),
            (&["open"], MissingRequiredArgument),
            (&["open", "--from", "front"], MissingRequiredArgument),
            (&["open", "a.json", "--fast"], UnknownArgument),
            (&["open", "a.json", "--size", "64x36"], UnknownArgument),
            (&["open", "a.json", "--from"], InvalidValue),
            (&["open", "a.json", "--add-shapes"], InvalidValue),
            (&["open", "a.json", "--add-shapes", "many"], ValueValidation),
            (&["bench"], MissingRequiredArgument),
            (&["bench", "--size", "64x36"], MissingRequiredArgument),
            (&["bench", "a.json", "--fast"], UnknownArgument),
            (&["bench", "a.json", "--from"], InvalidValue),
            (&["bench", "a.json", "--size", "big"], ValueValidation),
            (&["bench", "a.json", "--add-shapes=-5"], ValueValidation),
        ] {
            assert_eq!(parse(arguments), Err(problem), "{arguments:?}");
        }
    }

    #[test]
    fn rejects_a_picture_it_cannot_understand() {
        use ErrorKind::*;
        for (arguments, problem) in [
            (&[][..], MissingRequiredArgument),
            (&["a.json"], MissingRequiredArgument),
            (&["a.json", "b.json"], ValueValidation),
            (&["a.json", "--size", "64x36"], MissingRequiredArgument),
            (&["a.json", "a.png", "--fast"], UnknownArgument),
            (&["a.json", "a.png", "--size"], InvalidValue),
            (&["a.json", "a.png", "--size", "big"], ValueValidation),
            (&["a.json", "a.png", "--position", "0,2"], ValueValidation),
            (
                &["a.json", "a.png", "--look-at", "0,2,nan"],
                ValueValidation,
            ),
            (
                &["a.json", "a.png", "--position", "0,2,10"],
                MissingRequiredArgument,
            ),
            (
                &["a.json", "a.png", "--look-at", "0,2,10"],
                MissingRequiredArgument,
            ),
            (
                &["a.json", "a.png", "--from", "hill", "--look-at", "0,2,10"],
                ArgumentConflict,
            ),
        ] {
            assert_eq!(
                parse(&[&["picture"], arguments].concat()),
                Err(problem),
                "{arguments:?}"
            );
        }
    }
}
