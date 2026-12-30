use std::{
    fs,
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
        &["picture", "--help"],
        &["list", "--help"],
        &["open", "--help"],
    ] {
        let output = groundwork(arguments);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with("Usage: groundwork"), "{text}");
        assert!(text.contains("--version"), "{text}");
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
fn rejects_an_unknown_argument() {
    let output = groundwork(&["fly"]);
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.starts_with("Unknown argument: fly\n"), "{text}");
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
fn a_scene_it_cannot_list_is_an_error() {
    let output = groundwork(&["list", "tests/nowhere.json"]);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(
        text.starts_with("Couldn't read tests/nowhere.json: "),
        "{text}"
    );

    for arguments in [&["list"][..], &["list", "--all"], &["list", "a", "b"]] {
        let output = groundwork(arguments);
        assert_eq!(output.status.code(), Some(2));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.starts_with("`list` takes a scene file\n"), "{text}");
    }
}

#[test]
fn open_takes_nothing_after_it() {
    let output = groundwork(&["open", "scene.json"]);
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(
        text.starts_with("`open` takes nothing after it\n"),
        "{text}"
    );
}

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
fn a_scene_matches_its_stored_picture() {
    let (_, png) = draw("boxes", "tests/boxes.json", &["--size", "640x360"]);
    assert!(
        png == fs::read("tests/boxes.png").unwrap(),
        "{}/boxes.png isn't the same as tests/boxes.png. If the graphics driver is another \
         version, run ./setup.sh. If the picture should change, look at it and copy it over.",
        env!("CARGO_TARGET_TMPDIR")
    );
}

#[test]
fn draws_from_a_viewpoint_or_a_position() {
    let draw = |name, options: &[&str]| {
        let options = [&["--size", "64x36"], options].concat();
        draw(name, "tests/boxes.json", &options).1
    };
    let front = ["--position", "3,4,11", "--look-at", "0,1,0"];
    let above = ["--position", "0,16,0", "--look-at", "0,0,0"];
    assert!(draw("first", &[]) == draw("front", &front));
    assert!(draw("from", &["--from", "above"]) == draw("above", &above));
    assert!(draw("first", &[]) != draw("above", &above));
}

#[test]
fn a_viewpoint_it_cannot_find_is_an_error() {
    let no_viewpoints = format!("{}/no_viewpoints.json", env!("CARGO_TARGET_TMPDIR"));
    fs::write(
        &no_viewpoints,
        r#"{ "format": 1, "entities": [], "viewpoints": [] }"#,
    )
    .unwrap();
    for (scene, options, problem) in [
        (
            "tests/boxes.json",
            &["--from", "hill"][..],
            "no viewpoint `hill`. It has: front, above",
        ),
        (
            &no_viewpoints,
            &[],
            "no viewpoints. Give --position and --look-at instead",
        ),
    ] {
        let output = groundwork(&[&["picture", scene, "never.png"], options].concat());
        assert_eq!(output.status.code(), Some(1));
        let text = String::from_utf8(output.stderr).unwrap();
        assert_eq!(text, format!("{scene} has {problem}\n"));
        assert!(!fs::exists("never.png").unwrap());
    }
}

#[test]
fn warns_about_each_model_it_skips() {
    let (output, _) = draw("sample", "tests/sample.json", &["--size", "64x36"]);
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Skipped hut: models like models/hut.glb can't be drawn yet\n"
    );
}

#[test]
fn rejects_a_picture_it_cannot_understand() {
    let files = "`picture` takes a scene file, then a file to save";
    let from = "Give either --from, or both --position and --look-at";
    for (arguments, problem) in [
        (&[][..], files),
        (&["a.json"], files),
        (&["--fast", "a.json", "a.png"], files),
        (&["a.json", "--size", "64x36"], files),
        (&["a.json", "a.png", "--fast"], "Unknown argument: --fast"),
        (&["a.json", "a.png", "--size"], "--size needs a value"),
        (&["a.json", "a.png", "--size", "big"], "Not a size: big"),
        (
            &["a.json", "a.png", "--position", "0,2"],
            "Not a point like 0,2,10: 0,2",
        ),
        (
            &["a.json", "a.png", "--look-at", "0,2,nan"],
            "Not a point like 0,2,10: 0,2,nan",
        ),
        (&["a.json", "a.png", "--position", "0,2,10"], from),
        (
            &["a.json", "a.png", "--from", "hill", "--look-at", "0,2,10"],
            from,
        ),
    ] {
        let output = groundwork(&[&["picture"], arguments].concat());
        assert_eq!(output.status.code(), Some(2));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.starts_with(&format!("{problem}\n")), "{text}");
    }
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
