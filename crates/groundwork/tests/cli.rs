use std::{
    fs, io,
    process::{Command, Output},
};

fn groundwork(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_groundwork"))
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn prints_help() {
    for arguments in [
        &["--help"][..],
        &["-h"],
        &[],
        &["--help", "picture"],
        &["list", "--help"],
        &["add", "--help"],
        &["change", "--help"],
        &["remove", "--help"],
        &["open", "--help"],
        &["picture", "--help"],
        &["bench", "--help"],
    ] {
        let output = groundwork(arguments);
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        assert!(!output.stdout.is_empty(), "{arguments:?}");
    }
}

#[test]
fn prints_version() {
    for argument in ["--version", "-V"] {
        let output = groundwork(&[argument]);
        assert!(output.status.success());
        assert_eq!(output.stdout, b"groundwork 0.1.0\n");
    }
}

#[test]
fn a_mistake_in_what_you_type_exits_with_2() {
    for arguments in [
        &["fly"][..],
        &["list"],
        &["list", "--all"],
        &["list", "a.json", "b.json"],
        &["add", "a.json", "--position", "0,0,0"],
        &["add", "a.json", "box"],
        &["add", "a.json", "sphere", "--position", "0,0,0"],
        &["add", "a.json", "box", "--position", "here"],
        &[
            "add",
            "a.json",
            "box",
            "--position",
            "0,0,0",
            "--size",
            "1,0,1",
        ],
        &["remove", "a.json"],
        &["remove", "a.json", "crate", "hut"],
        &["change", "a.json"],
        &["change", "a.json", "crate"],
        &["change", "a.json", "--by", "0,5,0"],
        &["change", "a.json", "crate", "--by", "up"],
        &[
            "change",
            "a.json",
            "crate",
            "--by",
            "0,5,0",
            "--position",
            "0,5,0",
        ],
        &["change", "a.json", "crate", "--size", "1,0,1"],
        &["change", "a.json", "crate", "--size", "-1,1,1"],
        &["change", "a.json", "crate", "--color", "red"],
        &["change", "a.json", "crate", "--fast"],
        &["open"],
        &["open", "--from", "front"],
        &["open", "a.json", "--fast"],
        &["open", "a.json", "--size", "64x36"],
        &["open", "a.json", "--from"],
        &["open", "a.json", "--add-shapes"],
        &["open", "a.json", "--add-shapes", "many"],
        &["bench"],
        &["bench", "--size", "64x36"],
        &["bench", "a.json", "--fast"],
        &["bench", "a.json", "--from"],
        &["bench", "a.json", "--size", "big"],
        &["bench", "a.json", "--add-shapes", "-5"],
        &["picture"],
        &["picture", "a.json"],
        &["picture", "a.json", "b.json"],
        &["picture", "a.json", "--size", "64x36"],
        &["picture", "a.json", "a.png", "--fast"],
        &["picture", "a.json", "a.png", "--size"],
        &["picture", "a.json", "a.png", "--size", "big"],
        &[
            "picture",
            "a.json",
            "a.png",
            "--position",
            "0,2",
            "--look-at",
            "0,1,0",
        ],
        &[
            "picture",
            "a.json",
            "a.png",
            "--position",
            "0,2,10",
            "--look-at",
            "0,2,nan",
        ],
        &["picture", "a.json", "a.png", "--position", "0,2,10"],
        &["picture", "a.json", "a.png", "--look-at", "0,2,10"],
        &[
            "picture",
            "a.json",
            "a.png",
            "--from",
            "hill",
            "--position",
            "0,2,10",
            "--look-at",
            "0,1,0",
        ],
        &[
            "picture",
            "a.json",
            "a.png",
            "--from",
            "hill",
            "--position",
            "0,2,10",
        ],
        &[
            "picture",
            "a.json",
            "a.png",
            "--from",
            "hill",
            "--look-at",
            "0,2,10",
        ],
    ] {
        let output = groundwork(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}");
        assert!(!output.stderr.is_empty(), "{arguments:?}");
    }
}

#[test]
fn lists_every_entity() {
    let output = groundwork(&["list", "tests/sample.json"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "\
k3v9x2m7q4t8w1zc  ground  box             [0, -1, 0]
p7d2n5r8y1b6h3fj  hut     models/hut.glb  [12, 0, -4]
"
    );
}

#[test]
fn list_stops_quietly_when_its_reader_closes_early() {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_groundwork"))
        .args(["list", "tests/sample.json"])
        .stdout(writer)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
    assert!(output.status.success(), "{}", output.status);
}

#[test]
#[cfg(target_os = "linux")]
fn a_list_it_cannot_print_is_an_error() {
    let full_disk = fs::File::create("/dev/full").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_groundwork"))
        .args(["list", "tests/sample.json"])
        .stdout(full_disk)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.starts_with("Couldn't print the list: "), "{text}");
}

#[test]
fn a_scene_it_cannot_list_is_an_error() {
    let output = groundwork(&["list", "tests/nowhere.json"]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(
        text.starts_with("Couldn't read tests/nowhere.json: "),
        "{text}"
    );
}

#[test]
fn a_viewpoint_it_cannot_find_is_an_error() {
    let no_viewpoints = format!("{}/no_viewpoints.json", env!("CARGO_TARGET_TMPDIR"));
    fs::write(
        &no_viewpoints,
        r#"{ "format": 1, "entities": [], "viewpoints": [] }"#,
    )
    .unwrap();
    for (arguments, problem) in [
        (
            &["picture", "tests/boxes.json", "never.png", "--from", "hill"][..],
            "The scene has no viewpoint `hill`. It has: front, above",
        ),
        (
            &["open", "tests/boxes.json", "--from", "hill"],
            "The scene has no viewpoint `hill`. It has: front, above",
        ),
        (
            &["bench", "tests/boxes.json", "--from", "hill"],
            "The scene has no viewpoint `hill`. It has: front, above",
        ),
        (
            &["picture", &no_viewpoints, "never.png"],
            "The scene has no viewpoints. Give --position and --look-at instead",
        ),
        (
            &["open", &no_viewpoints],
            "The scene has no viewpoints. Add one to the file",
        ),
        (
            &["bench", &no_viewpoints],
            "The scene has no viewpoints. Add one to the file",
        ),
    ] {
        let output = groundwork(arguments);
        assert_eq!(output.status.code(), Some(1));
        let text = String::from_utf8(output.stderr).unwrap();
        assert_eq!(text, format!("{problem}\n"));
        assert!(!fs::exists("never.png").unwrap());
    }
}

mod needs_vulkan {
    use super::*;

    fn draw(name: &str, scene: &str, options: &[&str]) -> (Output, Vec<u8>) {
        let file = format!("{}/{name}.png", env!("CARGO_TARGET_TMPDIR"));
        let _ = fs::remove_file(&file);
        let output = groundwork(&[&["picture", scene, &file], options].concat());
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.starts_with(&format!("Drew {file} with ")), "{text}");
        (output, fs::read(file).unwrap())
    }

    #[test]
    fn draws_a_picture_of_any_size() {
        for (name, size, header) in [
            ("default", &[][..], [1280_u32, 720]),
            ("small", &["--size", "64x36"], [64, 36]),
        ] {
            let (_, png) = draw(name, "tests/boxes.json", size);
            assert_eq!(png[16..24], header.map(u32::to_be_bytes).concat());
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_scene_matches_its_stored_pictures() {
        for (scene, viewpoint) in [
            ("boxes", "front"),
            ("boxes", "above"),
            ("slabs", "10_km_away"),
        ] {
            let name = format!("{scene}_{viewpoint}");
            let options = ["--from", viewpoint, "--size", "640x360"];
            let (_, png) = draw(&name, &format!("tests/{scene}.json"), &options);
            assert!(
                png == fs::read(format!("tests/{name}.png")).unwrap(),
                "{}/{name}.png isn't the same as tests/{name}.png. If the graphics driver is \
                 another version, run ./setup.sh. If the `png` crate changed, or the picture \
                 should change, look at it and copy it over.",
                env!("CARGO_TARGET_TMPDIR")
            );
        }
    }

    #[test]
    fn a_scene_10_km_out_gives_the_same_picture() {
        let (_, at_the_centre) = draw("at_the_centre", "tests/at_the_centre.json", &[]);
        let (_, far_out) = draw("10_km_out", "tests/10_km_out.json", &[]);
        assert!(
            at_the_centre == far_out,
            "at_the_centre.png and 10_km_out.png in {} differ. If you changed one scene, make the \
             same change to the other, with every x 10,000 more.",
            env!("CARGO_TARGET_TMPDIR")
        );
    }

    #[test]
    fn draws_from_a_viewpoint_or_a_position() {
        let draw_boxes = |name, options: &[&str]| {
            let options = [&["--size", "64x36"], options].concat();
            draw(name, "tests/boxes.json", &options).1
        };
        let front = draw_boxes("front", &["--position", "3,4,11", "--look-at", "0,1,0"]);
        let above = draw_boxes("above", &["--position", "0, 16, 0", "--look-at", "0,0,0"]);
        assert!(draw_boxes("first", &[]) == front);
        assert!(draw_boxes("from", &["--from", "above"]) == above);
        assert!(front != above);
    }

    #[test]
    fn warns_about_each_model_it_skips() {
        let (output, _) = draw("sample", "tests/sample.json", &["--size", "64x36"]);
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "Skipped hut: models like models/hut.glb can't be drawn yet\n"
        );
    }

    fn milliseconds(time: &str) -> Option<f64> {
        time.trim().strip_suffix(" ms")?.parse().ok()
    }

    #[test]
    fn bench_prints_how_long_the_frames_and_the_file_took() {
        let options = ["--from", "above", "--size", "64x36"];
        let output = groundwork(&[&["bench", "tests/boxes.json"], &options[..]].concat());
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let [first, header, rows @ .., last] = &lines[..] else {
            panic!("{text}");
        };
        assert!(
            first.starts_with("Drew 300 frames of 64x36 with "),
            "{text}"
        );
        assert_eq!(*header, "                     median    worst");
        let mut labels = vec![];
        for row in rows {
            let (label, times) = row.split_at(18);
            let (median, worst) = times.split_at(9);
            labels.push(label.trim());
            let has_no_graphics_time = label.starts_with("Graphics") && worst.ends_with(" n/a");
            assert!(
                milliseconds(median) <= milliseconds(worst)
                    && (milliseconds(worst).is_some() || has_no_graphics_time),
                "{text}"
            );
        }
        assert_eq!(
            labels,
            ["Processor", "Graphics", "Submit to finished", "Whole frame"]
        );
        let load_time = last.strip_prefix("Loading the file took ").unwrap();
        assert!(milliseconds(load_time).is_some(), "{text}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bench_draws_the_shapes_you_add() {
        let median_drawing_time = |shape_count| {
            let options = ["--size", "64x36", "--add-shapes", shape_count];
            let output = groundwork(&[&["bench", "tests/boxes.json"], &options[..]].concat());
            let text = String::from_utf8(output.stdout).unwrap();
            let row = text
                .lines()
                .find_map(|line| line.strip_prefix("Submit to finished"));
            milliseconds(&row.unwrap()[..9]).unwrap()
        };
        let none = median_drawing_time("0");
        let many = median_drawing_time("10000");
        assert!(
            many > 2.0 * none,
            "{many} ms with 10,000, {none} ms without"
        );
    }

    #[test]
    fn bench_warns_about_each_model_it_skips_and_a_debug_build() {
        let output = groundwork(&["bench", "tests/sample.json", "--size", "64x36"]);
        assert!(output.status.success(), "{output:?}");
        let debug_build = if cfg!(debug_assertions) {
            "Debug build: these times are too high\n"
        } else {
            ""
        };
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("Skipped hut: models like models/hut.glb can't be drawn yet\n{debug_build}")
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn bench_draws_1280x720_without_a_display() {
        let output = Command::new(env!("CARGO_BIN_EXE_groundwork"))
            .args(["bench", "tests/at_the_centre.json"])
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with("Drew 300 frames of 1280x720 "), "{text}");
    }

    #[test]
    fn bench_rejects_a_size_the_driver_cannot_draw() {
        let output = groundwork(&["bench", "tests/boxes.json", "--size", "0x36"]);
        assert_eq!(output.status.code(), Some(1));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.contains("A picture can't be 0x36. "), "{text}");
    }

    #[test]
    fn a_missing_vulkan_part_is_an_error() {
        let driver_for_another_chip = "/usr/share/vulkan/icd.d/asahi_icd.json";
        assert!(cfg!(target_os = "macos") || fs::exists(driver_for_another_chip).unwrap());
        for (variable, path, problem) in [
            (
                "VK_LAYER_PATH",
                "/nowhere",
                "The Vulkan validation layer is missing",
            ),
            ("VK_DRIVER_FILES", "/nowhere", "graphics driver"),
            (
                "VK_DRIVER_FILES",
                driver_for_another_chip,
                "graphics driver",
            ),
        ] {
            let file = format!("{}/missing.png", env!("CARGO_TARGET_TMPDIR"));
            let _ = fs::remove_file(&file);
            let output = Command::new(env!("CARGO_BIN_EXE_groundwork"))
                .args(["picture", "tests/boxes.json", &file])
                .env(variable, path)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1));
            let text = String::from_utf8(output.stderr).unwrap();
            assert!(text.contains(problem), "{text}");
            assert!(text.contains("Run ./setup.sh"), "{text}");
            assert!(!fs::exists(file).unwrap());
        }
    }
}
