#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// A virtual display with a window manager, and `groundwork open` running on it.
struct Desktop {
    name: String,
    framebuffer: String,
    programs: Vec<Child>,
}

impl Desktop {
    fn start(test: &str) -> Self {
        let folder = format!("{}/{test}", env!("CARGO_TARGET_TMPDIR"));
        fs::create_dir_all(&folder).unwrap();
        let mut display = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1920x1080x24"])
            .args(["-fbdir", &folder])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Xvfb is missing. Run ./setup.sh to fix this.");
        let mut desktop = Self {
            name: format!(":{}", wait_for_line(&mut display, |_| true)),
            framebuffer: format!("{folder}/Xvfb_screen0"),
            programs: vec![display],
        };
        let mut window_manager = desktop
            .command("openbox")
            .args(["--startup", "echo ready"])
            .spawn()
            .unwrap();
        // It loses windows that open while it starts.
        wait_for_line(&mut window_manager, |line| line == "ready");
        desktop.programs.push(window_manager);
        desktop.run("xdotool mousemove 1919 1079");
        desktop
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env("DISPLAY", &self.name)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn run(&self, command: &str) {
        let (program, arguments) = command.split_once(' ').unwrap();
        let output = self
            .command(program)
            .args(arguments.split(' '))
            .output()
            .unwrap();
        assert!(output.status.success(), "{command}: {output:?}");
    }

    #[track_caller]
    fn wait_for_sky(&self, pixels: usize) {
        let start = Instant::now();
        while self.sky_pixels() != pixels {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{} sky pixels on screen, not {pixels}",
                self.sky_pixels()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Reads the X window dump that Xvfb keeps up to date: a header, a colour table, then pixels.
    fn sky_pixels(&self) -> usize {
        let dump = fs::read(&self.framebuffer).unwrap();
        let field =
            |index: usize| u32::from_be_bytes(dump[index * 4..][..4].try_into().unwrap()) as usize;
        let (header_bytes, colours) = (field(0), field(19));
        dump[header_bytes + colours * 12..]
            .as_chunks()
            .0
            .iter()
            .filter(|&&[blue, green, red, _]| [red, green, blue] == [135, 206, 235])
            .count()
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
fn a_window_shows_the_sky_until_it_is_closed() {
    let desktop = Desktop::start("window");
    let app = desktop
        .command(env!("CARGO_BIN_EXE_groundwork"))
        .arg("open")
        .spawn()
        .unwrap();

    desktop.wait_for_sky(1280 * 720);
    for (width, height) in [(640, 480), (1601, 901), (320, 180), (800, 600)] {
        desktop.run(&format!(
            "xdotool search --name ^Groundwork$ windowsize {width} {height}"
        ));
        desktop.wait_for_sky(width * height);
    }
    desktop.run("xdotool search --name ^Groundwork$ windowminimize");
    desktop.wait_for_sky(0);
    desktop.run("xdotool search --name ^Groundwork$ windowactivate");
    desktop.wait_for_sky(800 * 600);
    desktop.run("wmctrl -c Groundwork");

    let output = app.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.starts_with("Opened a window of 1280x720 pixels with "),
        "{text}"
    );
}
