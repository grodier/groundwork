use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const SHARED_LINTS: &str = "[lints]\nworkspace = true\n";

/// Checks a workspace holding `world` and `render`, each with the given lines in its Cargo.toml.
fn check(test: &str, world: &str, render: &str) -> Output {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
            [workspace]
            members = ["world", "render"]
            resolver = "3"

            [workspace.lints.rust]
            unsafe_code = "forbid"

            [workspace.metadata]
            unsafe-parts = ["render"]

            [workspace.metadata.libraries]
            ash = ["render"]
            egui = ["render", "tools"]
            glam = ["*"]
        "#,
    )
    .unwrap();
    for (name, lines) in [("world", world), ("render", render)] {
        fs::create_dir_all(root.join(name).join("src")).unwrap();
        fs::write(root.join(name).join("src/lib.rs"), "").unwrap();
        fs::write(
            root.join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nedition = \"2024\"\n{lines}"),
        )
        .unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_part-rules"))
        .current_dir(root)
        .output()
        .unwrap()
}

#[track_caller]
fn assert_rejected(output: &Output, message: &str) {
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains(message), "{text}");
}

#[test]
fn accepts_parts_that_keep_the_rules() {
    let output = check(
        "accepts",
        &format!("{SHARED_LINTS}[dependencies]\nglam = \"0.30\""),
        "[dependencies]\nash = \"0.38\"\negui = \"0.33\"\nglam = \"0.30\"\nworld.path = \"../world\"",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn rejects_a_library_listed_for_another_part() {
    let output = check(
        "another_part",
        &format!("{SHARED_LINTS}[dependencies]\nash = \"0.38\"\negui = \"0.33\""),
        "",
    );
    assert_rejected(&output, "`world` uses `ash`, which only `render` may use");
    assert_rejected(
        &output,
        "`world` uses `egui`, which only `render` and `tools` may use",
    );
}

#[test]
fn rejects_an_unlisted_library() {
    let output = check(
        "unlisted",
        &format!("{SHARED_LINTS}[dependencies]\nrand = \"0.9\""),
        "",
    );
    assert_rejected(
        &output,
        "`world` uses `rand`, which isn't listed, so no part may use it",
    );
}

#[test]
fn rejects_a_library_however_it_is_added() {
    for (test, lines) in [
        ("test_library", "[dev-dependencies]\nash = \"0.38\""),
        ("build_library", "[build-dependencies]\nash = \"0.38\""),
        (
            "mac_library",
            "[target.'cfg(target_os = \"macos\")'.dependencies]\nash = \"0.38\"",
        ),
        (
            "optional_library",
            "[dependencies]\nash = { version = \"0.38\", optional = true }",
        ),
        (
            "renamed_library",
            "[dependencies]\nglam = { package = \"ash\", version = \"0.38\" }",
        ),
    ] {
        let output = check(test, &format!("{SHARED_LINTS}{lines}"), "");
        assert_rejected(&output, "`world` uses `ash`, which only `render` may use");
    }
}

#[test]
fn rejects_an_unlisted_part_without_the_shared_lints() {
    for (test, lines) in [
        ("no_lints", ""),
        ("own_lints", "[lints.rust]\nunsafe_code = \"allow\""),
    ] {
        let output = check(test, lines, "");
        assert_rejected(&output, "`world` opts out of the shared lint settings");
    }
}
