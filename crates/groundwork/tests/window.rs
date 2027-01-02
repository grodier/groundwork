#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{BufRead, BufReader},
    ops::Range,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use glam::{DVec3, dvec3};
use render::{Camera, draw_picture};

const BOXES: &str = "tests/boxes.json";
const SKY: [u8; 3] = [135, 206, 235];
const WHITE: [u8; 3] = [255, 255, 255];
const DEBUG_BOX_COLUMNS: Range<usize> = 8..353;
const DEBUG_BOX_ROWS: Range<usize> = 8..125;
const GRAPHICS_LINE: Range<usize> = 59..74;
const POSITION_LINE: Range<usize> = 89..104;
const FACING_LINE: Range<usize> = 104..119;
const TEXT_LINES: [Range<usize>; 6] = [
    14..29,
    29..44,
    44..59,
    GRAPHICS_LINE,
    POSITION_LINE,
    FACING_LINE,
];

struct Desktop {
    display: String,
    framebuffer: String,
    programs: Vec<Child>,
}

impl Desktop {
    fn start(name: &str) -> Self {
        let folder = format!("{}/{name}", env!("CARGO_TARGET_TMPDIR"));
        fs::create_dir_all(&folder).unwrap();
        let mut xvfb = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1920x1080x24"])
            .args(["-nocursor", "-fbdir", &folder])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Xvfb is missing. Run ./setup.sh to fix this.");
        let mut desktop = Self {
            display: format!(":{}", wait_for_line(&mut xvfb, |_| true)),
            framebuffer: format!("{folder}/Xvfb_screen0"),
            programs: vec![xvfb],
        };
        let mut window_manager = desktop
            .command("openbox")
            .args(["--startup", "echo ready"])
            .spawn()
            .unwrap();
        wait_for_line(&mut window_manager, |line| line == "ready");
        desktop.programs.push(window_manager);
        desktop
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.env("DISPLAY", &self.display).stdout(Stdio::piped());
        command
    }

    fn open_boxes(&self, viewpoint: &str) -> Child {
        self.command(env!("CARGO_BIN_EXE_groundwork"))
            .args(["open", BOXES, "--from", viewpoint])
            .spawn()
            .unwrap()
    }

    #[track_caller]
    fn close(&self, app: Child) -> String {
        let closed = self.command("wmctrl").args(["-c", "Groundwork"]).status();
        assert!(closed.unwrap().success());
        let output = app.wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn xdotool(&self, arguments: &str) -> String {
        let output = self
            .command("xdotool")
            .args(arguments.split(' '))
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn screen(&self) -> Screen {
        let xwd_dump = fs::read(&self.framebuffer).unwrap();
        let field = |index: usize| {
            u32::from_be_bytes(xwd_dump[index * 4..][..4].try_into().unwrap()) as usize
        };
        let (header_bytes, width, colours) = (field(0), field(4), field(19));
        let pixels = xwd_dump[header_bytes + colours * 12..]
            .as_chunks()
            .0
            .iter()
            .map(|&[blue, green, red, _]| [red, green, blue])
            .collect();
        Screen { width, pixels }
    }

    #[track_caller]
    fn wait_for_picture(&self, camera: &Camera, width: u32, height: u32) -> (usize, usize) {
        let entities = world::read_scene(Path::new(BOXES)).unwrap().entities;
        let picture = draw_picture(&entities, camera, width, height).unwrap();
        let rgba_pixels = picture.rgba_pixels.as_chunks().0;
        let picture = Screen {
            width: width as usize,
            pixels: rgba_pixels.iter().map(|&[r, g, b, _]| [r, g, b]).collect(),
        };
        let mut corner = None;
        self.wait_until("the picture", |screen| {
            corner = screen.find(&picture);
            corner.is_some()
        });
        corner.unwrap()
    }

    #[track_caller]
    fn wait_until(&self, wanted: &str, mut is_met: impl FnMut(&Screen) -> bool) {
        let start = Instant::now();
        while !is_met(&self.screen()) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "Never saw {wanted}. The last screen is {}",
                self.framebuffer
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[track_caller]
    fn wait_for_changes(&self, count: usize, view: impl Fn(&Screen) -> Vec<[u8; 3]>) {
        let mut last = view(&self.screen());
        for change in 1..=count {
            self.wait_until(&format!("change {change} of {count}"), |screen| {
                let view = view(screen);
                let has_changed = view != last;
                last = view;
                has_changed
            });
        }
    }

    #[track_caller]
    fn wait_until_still(&self, view: impl Fn(&Screen) -> Vec<[u8; 3]>) -> Vec<[u8; 3]> {
        let mut last = view(&self.screen());
        self.wait_until("the view stop", |_| {
            thread::sleep(Duration::from_millis(300));
            let view = view(&self.screen());
            let is_still = view == last;
            last = view;
            is_still
        });
        last
    }

    #[track_caller]
    fn wait_until_app_has_mouse(&self, view: impl Fn(&Screen) -> Vec<[u8; 3]>) {
        let start = view(&self.screen());
        self.wait_until("the mouse turn the view", |screen| {
            self.xdotool("mousemove_relative -- 0 -100");
            view(screen) != start
        });
    }
}

struct Screen {
    width: usize,
    pixels: Vec<[u8; 3]>,
}

impl Screen {
    fn is_sky(&self, (x, y): (usize, usize)) -> bool {
        self.pixels[y * self.width + x] == SKY
    }

    fn height(&self) -> usize {
        self.pixels.len() / self.width
    }

    fn view_without_debug_box(
        &self,
        (left, top): (usize, usize),
        width: usize,
        height: usize,
    ) -> impl Iterator<Item = [u8; 3]> {
        (0..height).flat_map(move |y| {
            let row = &self.pixels[(top + y) * self.width + left..][..width];
            let panel = if DEBUG_BOX_ROWS.contains(&y) {
                DEBUG_BOX_COLUMNS
            } else {
                0..0
            };
            row[..panel.start].iter().chain(&row[panel.end..]).copied()
        })
    }

    fn find(&self, picture: &Screen) -> Option<(usize, usize)> {
        let (width, height) = (picture.width, picture.height());
        let rows = 0..=self.height().checked_sub(height)?;
        let columns = 0..=self.width.checked_sub(width)?;
        rows.flat_map(|top| columns.clone().map(move |left| (left, top)))
            .find(|&corner| {
                self.view_without_debug_box(corner, width, height)
                    .eq(picture.view_without_debug_box((0, 0), width, height))
            })
    }

    fn has_debug_text(&self, (left, top): (usize, usize)) -> bool {
        let row = |y| &self.pixels[(top + y) * self.width + left..][DEBUG_BOX_COLUMNS];
        let mut lines = TEXT_LINES.into_iter();
        let beside_text = row(20)[0];
        let is_darkened_sky = |(part, sky): (u8, u8)| part > 0 && part < sky / 2;
        beside_text.into_iter().zip(SKY).all(is_darkened_sky)
            && lines.all(|mut line| line.any(|y| row(y).contains(&WHITE)))
    }

    fn letters_without_background(
        &self,
        (left, top): (usize, usize),
        line: Range<usize>,
    ) -> Vec<[u8; 3]> {
        let rows = self.pixels.chunks_exact(self.width).skip(top);
        rows.take(line.end)
            .skip(line.start)
            .flat_map(|row| &row[left..][DEBUG_BOX_COLUMNS])
            .map(|&pixel| if pixel == WHITE { WHITE } else { [0; 3] })
            .collect()
    }
}

fn wait_for_line(program: &mut Child, wanted: impl Fn(&str) -> bool) -> String {
    BufReader::new(program.stdout.as_mut().unwrap())
        .lines()
        .map(Result::unwrap)
        .find(|line| wanted(line))
        .unwrap()
}

impl Drop for Desktop {
    fn drop(&mut self) {
        for program in self.programs.iter_mut().rev() {
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}

#[test]
fn a_window_shows_the_same_as_a_picture_until_it_is_closed() {
    let desktop = Desktop::start("picture");
    let app = desktop.open_boxes("front");

    let front = Camera::looking_at(dvec3(3.0, 4.0, 11.0), dvec3(0.0, 1.0, 0.0)).unwrap();
    let wait_for_window = |width, height| {
        let corner = desktop.wait_for_picture(&front, width, height);
        desktop.wait_until("the debug text", |screen| screen.has_debug_text(corner));
        corner
    };
    let (left, top) = wait_for_window(1280, 720);
    const MORE_CHANGES_THAN_THE_FIRST_TIME: usize = 2;
    desktop.wait_for_changes(MORE_CHANGES_THAN_THE_FIRST_TIME, |screen| {
        screen.letters_without_background((left, top), GRAPHICS_LINE)
    });
    let resize = |width: u32, height: u32| {
        desktop.xdotool(&format!(
            "search --name ^Groundwork$ windowsize {width} {height}"
        ));
    };
    for (width, height) in [(640, 480), (1601, 901)] {
        resize(width, height);
        wait_for_window(width, height);
    }
    resize(100, 100);
    let (smallest_width, smallest_height) = (384, 216);
    wait_for_window(smallest_width, smallest_height);
    resize(800, 600);
    wait_for_window(800, 600);
    desktop.xdotool("search --name ^Groundwork$ windowminimize");
    desktop.wait_until("an empty desktop", |screen| !screen.pixels.contains(&SKY));
    desktop.xdotool("search --name ^Groundwork$ windowactivate");
    wait_for_window(800, 600);
    let text = desktop.close(app);
    assert!(
        text.starts_with("Opened a window of 1280x720 pixels with "),
        "{text}"
    );
}

#[test]
fn the_mouse_and_keys_fly_you_around() {
    let desktop = Desktop::start("flying");
    let app = desktop.open_boxes("above");
    let position = dvec3(0.0, 16.0, 0.0);
    let straight_down = Camera::looking_at(position, DVec3::ZERO).unwrap();
    let (left, top) = desktop.wait_for_picture(&straight_down, 1280, 720);

    const MOUSE_STEPS_PER_DEGREE: i32 = 10;
    let turn = |degrees_right: i32, degrees_down: i32| {
        let [x, y] = [degrees_right, degrees_down].map(|degrees| degrees * MOUSE_STEPS_PER_DEGREE);
        desktop.xdotool(&format!("mousemove_relative -- {x} {y}"));
    };
    desktop.wait_until_app_has_mouse(|screen| {
        screen
            .view_without_debug_box((left, top), 1280, 720)
            .collect()
    });
    turn(0, 180);
    desktop.wait_for_picture(&straight_down, 1280, 720);

    let shown_place = || {
        [POSITION_LINE, FACING_LINE].map(|line| {
            desktop.wait_until_still(|screen| {
                screen.letters_without_background((left, top), line.clone())
            })
        })
    };
    let [position_text_at_start, facing_text_at_start] = shown_place();

    let look_from_here = |direction| Camera::looking_at(position, position + direction).unwrap();
    turn(90, 0);
    turn(0, -30);
    let camera = look_from_here(dvec3(1.0, -f64::sqrt(3.0), 0.0));
    desktop.wait_for_picture(&camera, 1280, 720);
    let [position_text_after_turning, facing_text_after_turning] = shown_place();
    assert!(
        position_text_after_turning == position_text_at_start,
        "turning changed the position"
    );
    assert!(
        facing_text_after_turning != facing_text_at_start,
        "turning left the facing as it was"
    );

    turn(-90, -180);
    turn(0, 120);
    let camera = look_from_here(dvec3(0.0, -1.0, -f64::sqrt(3.0)));
    desktop.wait_for_picture(&camera, 1280, 720);
    let [position_text_before_flying, facing_text_before_flying] = shown_place();

    let middle = (left + 640, top + 360);
    let bottom = (left + 640, top + 719);
    let bottom_corners = [(left, top + 719), (left + 1279, top + 719)];
    let press_until = |key: &str, wanted: &str, is_met: &dyn Fn(&Screen) -> bool| {
        desktop.xdotool(&format!("keydown {key}"));
        desktop.wait_until(wanted, is_met);
        desktop.xdotool(&format!("keyup {key}"));
    };
    let sees = |ahead_is_sky, corners_are_sky: [bool; 2]| {
        move |screen: &Screen| {
            screen.is_sky(middle) == ahead_is_sky
                && bottom_corners.map(|corner| screen.is_sky(corner)) == corners_are_sky
        }
    };
    press_until("q", "ground ahead", &sees(false, [false, false]));
    press_until(
        "e",
        "sky ahead and in the corners",
        &sees(true, [true, true]),
    );
    press_until("q", "ground ahead again", &sees(false, [false, false]));
    press_until("s", "sky in the corners", &sees(false, [true, true]));
    press_until("w", "ground everywhere", &sees(false, [false, false]));
    press_until("d", "sky on the right", &sees(false, [false, true]));
    press_until("a", "sky on the left", &sees(false, [true, false]));

    let start = Instant::now();
    desktop.xdotool("keydown shift");
    press_until("e", "sky below", &|screen| screen.is_sky(bottom));
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "Shift took {:?} to climb 17 metres",
        start.elapsed()
    );
    let [position_text_after_flying, facing_text_after_flying] = shown_place();
    assert!(
        position_text_after_flying != position_text_before_flying,
        "flying left the position as it was"
    );
    assert!(
        facing_text_after_flying == facing_text_before_flying,
        "flying changed the facing"
    );
    desktop.close(app);
}

#[test]
fn freeing_the_mouse_keeps_you_still_until_you_click() {
    let desktop = Desktop::start("free_mouse");
    let active_window = || desktop.xdotool("getactivewindow").trim().to_owned();

    let mut other_app = desktop.open_boxes("above");
    let straight_down = Camera::looking_at(dvec3(0.0, 16.0, 0.0), DVec3::ZERO).unwrap();
    let other_corner = desktop.wait_for_picture(&straight_down, 1280, 720);
    // why: an app takes the mouse when its window opens. Later, that would steal a click.
    desktop.wait_until_app_has_mouse(|screen| {
        screen
            .view_without_debug_box(other_corner, 1280, 720)
            .collect()
    });
    let other_window = active_window();

    let app = desktop.open_boxes("front");
    let front = Camera::looking_at(dvec3(3.0, 4.0, 11.0), dvec3(0.0, 1.0, 0.0)).unwrap();
    desktop.wait_for_picture(&front, 1280, 720);
    let window = active_window();
    desktop.xdotool(&format!("windowmove --sync {other_window} 700 400"));
    desktop.xdotool(&format!(
        "windowsize --sync {window} 640 360 windowmove --sync {window} 0 0"
    ));
    let (left, top) = desktop.wait_for_picture(&front, 640, 360);
    let view = |screen: &Screen| {
        screen
            .view_without_debug_box((left, top), 640, 360)
            .collect::<Vec<_>>()
    };
    let click = || {
        let (x, y) = (left + 100, top + 100);
        desktop.wait_until("the mouse move freely", |_| {
            desktop.xdotool(&format!("mousemove {x} {y}"));
            let place = desktop.xdotool("getmouselocation");
            place.starts_with(&format!("x:{x} y:{y} "))
        });
        desktop.xdotool("click 1");
    };

    for free_the_mouse in [
        "key Escape",
        &format!("windowactivate --sync {other_window}"),
        &format!("windowactivate --sync {other_window} windowactivate --sync {window}"),
    ] {
        let start = view(&desktop.screen());
        desktop.xdotool("keydown w");
        desktop.wait_until("the view move", |screen| view(screen) != start);
        desktop.xdotool(free_the_mouse);
        let freed = desktop.wait_until_still(view);
        desktop.xdotool("mousemove_relative 50 0 mousemove_relative 50 0");
        let moved = desktop.wait_until_still(view);
        assert!(
            moved == freed,
            "the mouse turned the view after {free_the_mouse}"
        );
        desktop.xdotool("keyup w");

        click();
        desktop.xdotool("mousemove_relative 300 0");
        let clicked = desktop.wait_until_still(view);
        assert!(clicked == freed, "the view jumped after {free_the_mouse}");
        desktop.xdotool("mousemove_relative 50 0");
        desktop.wait_until("the view turn", |screen| view(screen) != freed);
    }
    other_app.kill().unwrap();
    other_app.wait().unwrap();
    desktop.close(app);
}

#[test]
fn stress_test_shapes_keep_moving() {
    let desktop = Desktop::start("stress_test_shapes");
    let app = desktop
        .command(env!("CARGO_BIN_EXE_groundwork"))
        .args(["open", BOXES, "--add-shapes", "100"])
        .spawn()
        .unwrap();
    let half_without_debug_box = |screen: &Screen| {
        let rows = screen.pixels.chunks_exact(screen.width);
        rows.flat_map(|row| &row[screen.width / 2..])
            .copied()
            .collect::<Vec<_>>()
    };
    const MORE_CHANGES_THAN_OPENING_A_WINDOW: usize = 10;
    desktop.wait_for_changes(MORE_CHANGES_THAN_OPENING_A_WINDOW, half_without_debug_box);
    desktop.close(app);
}

#[test]
fn bench_draws_the_whole_main_display() {
    let desktop = Desktop::start("bench");
    let output = desktop
        .command(env!("CARGO_BIN_EXE_groundwork"))
        .args(["bench", BOXES])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("Drew 300 frames of 1920x1080 "), "{text}");
}

#[test]
fn open_says_which_part_of_vulkan_is_missing() {
    let broken_library_folder = concat!(env!("CARGO_TARGET_TMPDIR"), "/broken_library");
    fs::create_dir_all(broken_library_folder).unwrap();
    fs::write(format!("{broken_library_folder}/libvulkan.so.1"), "").unwrap();

    let desktop = Desktop::start("missing_part");
    for (variable, path, problem) in [
        (
            "VK_DRIVER_FILES",
            "/nowhere",
            "No graphics driver here supports Vulkan 1.3. Run ./setup.sh to fix this.\n",
        ),
        (
            "LD_LIBRARY_PATH",
            broken_library_folder,
            "Vulkan isn't installed. Run ./setup.sh to fix this. (",
        ),
    ] {
        let output = desktop
            .command(env!("CARGO_BIN_EXE_groundwork"))
            .args(["open", "tests/sample.json"])
            .env(variable, path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let text = String::from_utf8(output.stderr).unwrap();
        let skipped = "Skipped hut: models like models/hut.glb can't be drawn yet\n";
        let debug_build = if cfg!(debug_assertions) {
            "Debug build: these times are too high\n"
        } else {
            ""
        };
        assert!(
            text.starts_with(&format!("{skipped}{debug_build}{problem}")),
            "{variable}={path}: {text}"
        );
    }
}
