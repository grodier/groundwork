use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use glam::DVec3;
use world::read_scene;

const SCENE: &str = r##"{
  "format": 1,
  "entities": [
    { "id": "c8n3v6r1d9j4h7ps", "name": "red crate", "shape": "box",
      "position": [0, 0, 0], "size": [1, 1, 1], "color": "#c8553d" },
    { "id": "p7d2n5r8y1b6h3fj", "name": "hut", "model": "models/hut.glb", "position": [0, 0, 0] },
    { "id": "f2y7b5k9w3m8t1xq", "name": "twin", "shape": "box",
      "position": [5, 0, 0], "size": [1, 1, 1], "color": "#ffffff" },
    { "id": "z6h1p8s4n7c2v5gr", "name": "twin", "shape": "box",
      "position": [7, 0, 0], "size": [1, 1, 1], "color": "#000000" }
  ],
  "viewpoints": []
}
"##;

fn save_in_new_folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("edit_commands")
        .join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("scene.json"), SCENE).unwrap();
    folder
}

fn change(folder: &Path, arguments: &[&str]) -> Output {
    edit(folder, &[&["change", "scene.json"], arguments].concat())
}

fn edit(folder: &Path, arguments: &[&str]) -> Output {
    edit_printing_to(folder, arguments, Stdio::piped())
}

fn edit_printing_to(folder: &Path, arguments: &[&str], stdout: impl Into<Stdio>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_groundwork"))
        .args(arguments)
        .current_dir(folder)
        .stdout(stdout)
        .output()
        .unwrap()
}

#[track_caller]
fn assert_only_the_scene_is_in(folder: &Path) {
    let files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name())
        .collect();
    assert_eq!(files, ["scene.json"]);
}

#[test]
fn makes_every_change_it_is_given_and_prints_the_entity() {
    let folder = save_in_new_folder("every_option");
    for options in [
        &["--position", "-3,0,1", "--size", "2,3,4"][..],
        &["--by", "0,5,0", "--rotation", "0,90,0"],
        &["--color", "#0000ff", "--name", "blue crate"],
    ] {
        let output = change(&folder, &[&["c8n3v6r1d9j4h7ps"], options].concat());
        assert!(output.status.success(), "{output:?}");
        let printed = String::from_utf8(output.stdout).unwrap();
        assert!(printed.contains("c8n3v6r1d9j4h7ps"), "{printed}");
    }
    let entity = read_scene(&folder.join("scene.json"))
        .unwrap()
        .entities
        .swap_remove(0);
    assert_eq!(entity.name, "blue crate");
    assert_eq!(entity.position, DVec3::new(-3.0, 5.0, 1.0));
    let front = entity.rotation * DVec3::Z;
    assert!(front.abs_diff_eq(DVec3::X, 1e-12), "{front}");
    assert_eq!(
        entity.appearance,
        world::Appearance::Box {
            size: DVec3::new(2.0, 3.0, 4.0),
            srgb_color: [0, 0, 255],
        }
    );
}

#[test]
fn adds_what_it_is_given_and_prints_the_entity() {
    let folder = save_in_new_folder("add");
    let output = edit(
        &folder,
        &[
            "add",
            "scene.json",
            "box",
            "--position",
            "-3,0,1",
            "--rotation",
            "0,90,0",
            "--size",
            "3,1,2",
            "--color",
            "#0000ff",
            "--name",
            "blue box",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let entity = read_scene(&folder.join("scene.json"))
        .unwrap()
        .entities
        .pop()
        .unwrap();
    assert_eq!(entity.name, "blue box");
    assert_eq!(entity.position, DVec3::new(-3.0, 0.0, 1.0));
    let front = entity.rotation * DVec3::Z;
    assert!(front.abs_diff_eq(DVec3::X, 1e-12), "{front}");
    assert_eq!(
        entity.appearance,
        world::Appearance::Box {
            size: DVec3::new(3.0, 1.0, 2.0),
            srgb_color: [0, 0, 255],
        }
    );
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(printed.contains(&entity.id), "{printed}");
}

#[test]
fn removes_an_entity_by_name_or_id_and_prints_it() {
    for (id_or_name, id) in [
        ("red crate", "c8n3v6r1d9j4h7ps"),
        ("f2y7b5k9w3m8t1xq", "f2y7b5k9w3m8t1xq"),
    ] {
        let folder = save_in_new_folder("remove");
        let output = edit(&folder, &["remove", "scene.json", id_or_name]);
        assert!(output.status.success(), "{output:?}");
        let printed = String::from_utf8(output.stdout).unwrap();
        assert!(printed.contains(id), "{printed}");
        let entities = read_scene(&folder.join("scene.json")).unwrap().entities;
        assert_eq!(entities.len(), 3);
        assert!(entities.iter().all(|entity| entity.id != id));
    }
}

const ONE_OF_EACH_EDIT: [&[&str]; 3] = [
    &["add", "scene.json", "box", "--position", "0,0,0"],
    &["change", "scene.json", "red crate", "--by", "0,5,0"],
    &["remove", "scene.json", "red crate"],
];

#[test]
fn an_edit_succeeds_when_its_reader_closes_early() {
    for arguments in ONE_OF_EACH_EDIT {
        let folder = save_in_new_folder("closed_early");
        let before = read_scene(&folder.join("scene.json")).unwrap();
        let (reader, writer) = io::pipe().unwrap();
        drop(reader);
        let output = edit_printing_to(&folder, arguments, writer);
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        assert_ne!(read_scene(&folder.join("scene.json")).unwrap(), before);
    }
}

#[test]
#[cfg(target_os = "linux")]
fn an_edit_it_cannot_print_says_it_was_saved() {
    for arguments in ONE_OF_EACH_EDIT {
        let folder = save_in_new_folder("cannot_print");
        let before = read_scene(&folder.join("scene.json")).unwrap();
        let full_disk = File::create("/dev/full").unwrap();
        let output = edit_printing_to(&folder, arguments, full_disk);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.contains("saved"), "{text}");
        assert_ne!(read_scene(&folder.join("scene.json")).unwrap(), before);
    }
}

#[test]
fn many_adds_at_once_all_last_with_their_own_ids_and_names() {
    const ADDS: usize = 100;
    let folder = save_in_new_folder("adds_at_once");
    let scene_file = folder.join("scene.json");
    let before = read_scene(&scene_file).unwrap().entities;

    let locked_folder = File::open(&folder).unwrap();
    locked_folder.lock().unwrap();
    let commands: Vec<_> = (0..ADDS)
        .map(|x| {
            Command::new(env!("CARGO_BIN_EXE_groundwork"))
                .arg("add")
                .arg(&scene_file)
                .args(["box", "--position", &format!("{x},0,0")])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    drop(locked_folder);
    let outputs: Vec<_> = commands
        .into_iter()
        .map(|command| command.wait_with_output().unwrap())
        .collect();

    let entities = read_scene(&scene_file).unwrap().entities;
    assert_eq!(entities[..before.len()], before);
    let added = &entities[before.len()..];
    assert_eq!(added.len(), ADDS);
    let ids: HashSet<_> = entities.iter().map(|entity| &entity.id).collect();
    assert_eq!(ids.len(), entities.len());
    let names: HashSet<_> = added.iter().map(|entity| entity.name.clone()).collect();
    let expected_names = (2..=ADDS).map(|number| format!("box {number}"));
    assert_eq!(names, expected_names.chain(["box".into()]).collect());
    for (x, output) in (0_u32..).zip(outputs) {
        assert!(output.status.success(), "{output:?}");
        let entity = added
            .iter()
            .find(|entity| entity.position.x == f64::from(x))
            .unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        assert!(printed.contains(&entity.id), "{printed}");
    }
    assert_only_the_scene_is_in(&folder);
}

#[test]
fn an_entity_it_cannot_remove_is_an_error() {
    for (id_or_name, parts) in [
        ("twin", &["f2y7b5k9w3m8t1xq", "z6h1p8s4n7c2v5gr"][..]),
        ("crate", &["scene.json", "crate"]),
    ] {
        let folder = save_in_new_folder("cannot_remove");
        let output = edit(&folder, &["remove", "scene.json", id_or_name]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty());
        let text = String::from_utf8(output.stderr).unwrap();
        for part in parts {
            assert!(text.contains(part), "{text}");
        }
        assert_eq!(
            fs::read_to_string(folder.join("scene.json")).unwrap(),
            SCENE
        );
    }
}

#[test]
fn a_change_it_cannot_make_is_an_error() {
    for (arguments, parts) in [
        (
            &["twin", "--by", "0,5,0"][..],
            &["twin", "f2y7b5k9w3m8t1xq", "z6h1p8s4n7c2v5gr"][..],
        ),
        (&["crate", "--by", "0,5,0"], &["scene.json", "crate"]),
        (&["hut", "--size", "1,1,1"], &["hut"]),
        (&["hut", "--by", "0,5,0", "--color", "#ffffff"], &["hut"]),
    ] {
        let folder = save_in_new_folder("cannot_make");
        let output = change(&folder, arguments);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty());
        let text = String::from_utf8(output.stderr).unwrap();
        for part in parts {
            assert!(text.contains(part), "{text}");
        }
        assert_eq!(
            fs::read_to_string(folder.join("scene.json")).unwrap(),
            SCENE
        );
        assert_only_the_scene_is_in(&folder);
    }
}

#[test]
fn a_saved_hand_edit_and_many_changes_at_once_all_last() {
    const MOVES: u32 = 100;
    let folder = save_in_new_folder("at_once");
    let scene_file = folder.join("scene.json");

    let locked_folder = File::open(&folder).unwrap();
    locked_folder.lock().unwrap();
    let commands: Vec<_> = (0..MOVES)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_groundwork"))
                .arg("change")
                .arg(&scene_file)
                .args(["red crate", "--by", "0.1,0,0"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    fs::write(&scene_file, SCENE.replace("\"hut\"", "\"renamed by hand\"")).unwrap();
    drop(locked_folder);
    let mut all_succeeded = true;
    for mut command in commands {
        all_succeeded &= command.wait().unwrap().success();
    }

    let entities = read_scene(&scene_file).unwrap().entities;
    assert_eq!(entities[0].position.x, f64::from(MOVES) / 10.0);
    assert_eq!(entities[1].name, "renamed by hand");
    assert!(all_succeeded);
    assert_only_the_scene_is_in(&folder);
}

fn change_with_no_room_to_write(folder: &Path, shell_setup: &str) -> Output {
    Command::new("sh")
        .arg("-c")
        .arg(format!("{shell_setup} ulimit -f 0; exec \"$0\" \"$@\""))
        .arg(env!("CARGO_BIN_EXE_groundwork"))
        .args(["change", "scene.json", "red crate", "--by", "0,5,0"])
        .current_dir(folder)
        .output()
        .unwrap()
}

#[test]
fn a_failed_save_leaves_the_scene_as_it_was() {
    let folder = save_in_new_folder("failed_save");
    let output = change_with_no_room_to_write(&folder, "trap '' XFSZ;");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.starts_with("Couldn't save scene.json: "), "{text}");
    assert_eq!(
        fs::read_to_string(folder.join("scene.json")).unwrap(),
        SCENE
    );
    assert_only_the_scene_is_in(&folder);
}

#[test]
fn a_command_killed_while_saving_does_no_harm() {
    let folder = save_in_new_folder("killed");
    let output = change_with_no_room_to_write(&folder, "");
    assert!(output.status.signal().is_some(), "{output:?}");
    assert_eq!(
        fs::read_to_string(folder.join("scene.json")).unwrap(),
        SCENE
    );

    let output = change(&folder, &["red crate", "--by", "0,5,0"]);
    assert!(output.status.success(), "{output:?}");
    assert_only_the_scene_is_in(&folder);
}
