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

#[test]
fn draws_a_picture() {
    for (name, size, header) in [
        ("default.png", &[][..], [1280_u32, 720]),
        ("small.png", &["--size", "64x36"], [64, 36]),
    ] {
        let file = format!("{}/{name}", env!("CARGO_TARGET_TMPDIR"));
        let _ = fs::remove_file(&file);
        let output = groundwork(&[&["picture", &file], size].concat());
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(&format!("Drew {file} with ")), "{text}");
        let png = fs::read(file).unwrap();
        assert_eq!(png[16..24], header.map(u32::to_be_bytes).concat());
    }
}

#[test]
fn rejects_a_picture_it_cannot_understand() {
    for (arguments, problem) in [
        (
            &["picture"][..],
            "`picture` takes a file, then an optional --size",
        ),
        (
            &["picture", "--fast", "--size", "64x36"],
            "`picture` takes a file, then an optional --size",
        ),
        (
            &["picture", "--size"],
            "`picture` takes a file, then an optional --size",
        ),
        (&["picture", "a.png", "--size", "big"], "Not a size: big"),
    ] {
        let output = groundwork(arguments);
        assert_eq!(output.status.code(), Some(2));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.starts_with(problem), "{text}");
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
            .args(["picture", &file])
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
