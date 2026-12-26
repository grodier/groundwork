use std::process::{Command, Output};

fn groundwork(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_groundwork"))
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn prints_help() {
    for arguments in [&["--help"][..], &["-h"], &[]] {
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
