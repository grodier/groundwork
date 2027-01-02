use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use glam::{DQuat, DVec3};
use world::{
    Appearance, EditError, Entity, EntityChange, NewEntity, NewPosition, Scene, Shape, add_entity,
    change_entity, read_scene, remove_entity,
};

const SCENE: &str = r##"{
  "format": 1,
  "entities": [
    { "id": "g4t9w2k7m1x8q5zb", "name": "ground", "shape": "box", "position": [0, -1, 0], "size": [200, 1, 200], "color": "#5a8f4e" },
    { "id": "c8n3v6r1d9j4h7ps", "name": "red crate", "shape": "box", "position": [-3, 0.1, 1], "rotation": [20, -30, 25], "size": [2, 0.3, 2], "color": "#c8553d" },
    { "id": "p7d2n5r8y1b6h3fj", "name": "hut", "model": "models/hut.glb", "position": [12, 0, -4], "rotation": [0, 45, 0] },
    { "id": "f2y7b5k9w3m8t1xq", "name": "twin", "shape": "box", "position": [5, 0, 0], "size": [1, 1, 1], "color": "#ffffff" },
    { "id": "z6h1p8s4n7c2v5gr", "name": "twin", "shape": "box", "position": [7, 0, 0], "size": [1, 1, 1], "color": "#000000" }
  ],
  "viewpoints": [
    { "name": "start", "position": [3, 4, 11], "look_at": [0, 1, 0] },
    { "name": "above", "position": [0, 16.5, 0], "look_at": [0, 0, 0] }
  ]
}
"##;
const RED_CRATE: usize = 1;

fn save(test: &str, json: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("edit")
        .join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let scene_file = folder.join("scene.json");
    fs::write(&scene_file, json).unwrap();
    scene_file
}

fn move_to(x: f64, y: f64, z: f64) -> EntityChange {
    EntityChange {
        position: Some(NewPosition::At(DVec3::new(x, y, z))),
        ..Default::default()
    }
}

fn move_by(x: f64, y: f64, z: f64) -> EntityChange {
    EntityChange {
        position: Some(NewPosition::MovedBy(DVec3::new(x, y, z))),
        ..Default::default()
    }
}

#[track_caller]
fn assert_untouched(scene_file: &Path, json: &str) {
    assert_eq!(fs::read_to_string(scene_file).unwrap(), json);
    assert_nothing_left_behind(scene_file);
}

#[track_caller]
fn assert_nothing_left_behind(scene_file: &Path) {
    let files: Vec<_> = fs::read_dir(scene_file.parent().unwrap())
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files, [scene_file]);
}

fn grey_cube(name: Option<&str>) -> NewEntity {
    NewEntity {
        name: name.map(str::to_owned),
        shape: Shape::Box,
        position: DVec3::new(1.5, 0.0, -2.0),
        rotation_degrees: None,
        size: DVec3::ONE,
        srgb_color: [0xcc, 0xcc, 0xcc],
    }
}

const NO_ENTITIES: &str = r#"{
  "format": 1,
  "entities": [],
  "viewpoints": [
    { "name": "start", "position": [3, 4, 11], "look_at": [0, 1, 0] }
  ]
}
"#;

#[test]
fn adding_leaves_everything_else_unchanged() {
    for json in [NO_ENTITIES, SCENE] {
        for rotation_degrees in [None, Some(DVec3::new(0.0, 180.0, 0.0))] {
            let scene_file = save("add", json);
            let mut expected = read_scene(&scene_file).unwrap();
            let new = NewEntity {
                rotation_degrees,
                ..grey_cube(Some("new"))
            };

            let added = add_entity(&scene_file, &new).unwrap();

            assert_eq!(added.name, "new");
            assert_eq!(added.position, DVec3::new(1.5, 0.0, -2.0));
            let turn = rotation_degrees.map_or(0.0, |degrees| degrees.y.to_radians());
            assert_eq!(added.rotation, DQuat::from_rotation_y(turn));
            assert_eq!(
                added.appearance,
                Appearance::Box {
                    size: DVec3::ONE,
                    srgb_color: [0xcc, 0xcc, 0xcc],
                }
            );
            expected.entities.push(added);
            assert_eq!(read_scene(&scene_file).unwrap(), expected);
            assert_nothing_left_behind(&scene_file);
        }
    }
}

#[test]
fn an_added_entity_saves_no_rotation_unless_given_one() {
    let scene_file = save("add_line", NO_ENTITIES);
    let id = add_entity(&scene_file, &grey_cube(None)).unwrap().id;
    let line = format!(
        r##"{{ "id": "{id}", "name": "box", "shape": "box", "position": [1.5, 0, -2], "size": [1, 1, 1], "color": "#cccccc" }}"##
    );
    assert_eq!(
        fs::read_to_string(&scene_file).unwrap(),
        NO_ENTITIES.replace("[],", &format!("[\n    {line}\n  ],"))
    );
}

#[test]
fn removing_what_was_added_restores_the_file() {
    for json in [NO_ENTITIES, SCENE] {
        let scene_file = save("add_then_remove", json);
        let added = add_entity(&scene_file, &grey_cube(None)).unwrap();
        assert_eq!(remove_entity(&scene_file, &added.id).unwrap(), added);
        assert_untouched(&scene_file, json);
    }
}

#[test]
fn an_unnamed_entity_gets_the_first_free_name() {
    let scene_file = save("free_name", NO_ENTITIES);
    for (given, expected) in [
        (None, "box"),
        (None, "box 2"),
        (Some("box 4"), "box 4"),
        (None, "box 3"),
        (None, "box 5"),
        (Some("box"), "box"),
    ] {
        let added = add_entity(&scene_file, &grey_cube(given)).unwrap();
        assert_eq!(added.name, expected);
    }
}

#[test]
fn an_entity_that_would_break_the_scene_is_not_added() {
    let scene_file = save("cannot_add", SCENE);
    let flat = NewEntity {
        size: DVec3::new(1.0, 0.0, 1.0),
        ..grey_cube(None)
    };
    let error = add_entity(&scene_file, &flat).unwrap_err();
    assert!(matches!(error, EditError::File(_)), "{error:?}");
    assert_untouched(&scene_file, SCENE);
}

#[test]
fn removing_any_entity_leaves_the_rest_unchanged() {
    let scene_file = save("remove", SCENE);
    let all = read_scene(&scene_file).unwrap().entities;
    for (index, entity) in all.iter().enumerate() {
        fs::write(&scene_file, SCENE).unwrap();
        let mut expected = read_scene(&scene_file).unwrap();
        expected.entities.remove(index);

        assert_eq!(remove_entity(&scene_file, &entity.id).unwrap(), *entity);

        assert_eq!(read_scene(&scene_file).unwrap(), expected);
        assert_nothing_left_behind(&scene_file);
    }
}

#[test]
fn removing_the_only_entity_leaves_a_scene_that_can_be_added_to() {
    let scene_file = save("remove_only", SCENE);
    for entity in read_scene(&scene_file).unwrap().entities {
        remove_entity(&scene_file, &entity.id).unwrap();
    }
    let emptied = read_scene(&scene_file).unwrap();
    assert_eq!(emptied.entities, []);
    assert_eq!(emptied.viewpoints.len(), 2);
    add_entity(&scene_file, &grey_cube(None)).unwrap();
}

#[test]
fn a_shared_or_missing_name_removes_nothing() {
    let scene_file = save("cannot_remove", SCENE);
    let shared = remove_entity(&scene_file, "twin").unwrap_err();
    assert!(matches!(shared, EditError::SharedName(_)), "{shared:?}");
    let missing = remove_entity(&scene_file, "crate").unwrap_err();
    assert!(
        matches!(missing, EditError::NoSuchEntity { .. }),
        "{missing:?}"
    );
    assert_untouched(&scene_file, SCENE);
}

#[test]
fn each_option_changes_only_its_own_value() {
    type Expect = fn(&mut Entity);
    let cases: [(EntityChange, Expect); 7] = [
        (move_to(1.0, 2.0, -3.5), |entity| {
            entity.position = DVec3::new(1.0, 2.0, -3.5);
        }),
        (move_by(1.0, 5.0, -0.5), |entity| {
            entity.position = DVec3::new(-2.0, 5.1, 0.5);
        }),
        (
            EntityChange {
                rotation_degrees: Some(DVec3::new(0.0, 180.0, 0.0)),
                ..Default::default()
            },
            |entity| entity.rotation = DQuat::from_rotation_y(180_f64.to_radians()),
        ),
        (
            EntityChange {
                size: Some(DVec3::new(4.0, 0.6, 4.0)),
                ..Default::default()
            },
            |entity| {
                entity.appearance = Appearance::Box {
                    size: DVec3::new(4.0, 0.6, 4.0),
                    srgb_color: [0xc8, 0x55, 0x3d],
                }
            },
        ),
        (
            EntityChange {
                srgb_color: Some([0, 0x0f, 0xff]),
                ..Default::default()
            },
            |entity| {
                entity.appearance = Appearance::Box {
                    size: DVec3::new(2.0, 0.3, 2.0),
                    srgb_color: [0, 0x0f, 0xff],
                }
            },
        ),
        (
            EntityChange {
                name: Some("blue \"crate\"\n🟦".into()),
                ..Default::default()
            },
            |entity| entity.name = "blue \"crate\"\n🟦".into(),
        ),
        (
            EntityChange {
                size: Some(DVec3::ONE),
                name: Some("cube".into()),
                ..move_to(0.0, 0.0, 0.0)
            },
            |entity| {
                entity.appearance = Appearance::Box {
                    size: DVec3::ONE,
                    srgb_color: [0xc8, 0x55, 0x3d],
                };
                entity.name = "cube".into();
                entity.position = DVec3::ZERO;
            },
        ),
    ];
    for (change, expect) in cases {
        let scene_file = save("one_value", SCENE);
        let mut expected = read_scene(&scene_file).unwrap();
        expect(&mut expected.entities[RED_CRATE]);

        let printed = change_entity(&scene_file, "red crate", &change).unwrap();

        let changed = read_scene(&scene_file).unwrap();
        assert_eq!(changed, expected, "{change:?}");
        assert_eq!(printed, expected.entities[RED_CRATE]);
        assert_nothing_left_behind(&scene_file);
    }
}

#[test]
fn moves_and_turns_a_model() {
    let scene_file = save("model", SCENE);
    let change = EntityChange {
        rotation_degrees: Some(DVec3::ZERO),
        ..move_by(0.0, 1.0, 0.0)
    };
    let hut = change_entity(&scene_file, "hut", &change).unwrap();
    assert_eq!(hut.position, DVec3::new(12.0, 1.0, -4.0));
    assert_eq!(hut.rotation, DQuat::IDENTITY);
}

#[test]
fn a_change_rewrites_only_its_entitys_line() {
    let scene_file = save("one_line", SCENE);
    change_entity(&scene_file, "red crate", &move_by(0.0, 5.0, 0.0)).unwrap();
    assert_eq!(
        fs::read_to_string(&scene_file).unwrap(),
        SCENE.replace("[-3, 0.1, 1]", "[-3, 5.1, 1]")
    );
}

#[test]
fn lays_out_a_scene_typed_by_hand() {
    let typed = SCENE
        .replace(", \"position\"", ",\n      \"position\"")
        .replace("200", "200.0")
        .replace("\"format\": 1", "\"format\":1");
    let scene_file = save("by_hand", &typed);
    change_entity(&scene_file, "red crate", &move_by(0.0, 0.0, 0.0)).unwrap();
    assert_eq!(fs::read_to_string(&scene_file).unwrap(), SCENE);
}

#[test]
fn a_scene_without_viewpoints_stays_readable() {
    let entity = SCENE.lines().nth(4).unwrap().trim_end_matches(',');
    let scene_file = save(
        "no_viewpoints",
        &format!(r#"{{ "format": 1, "entities": [{entity}], "viewpoints": [] }}"#),
    );
    change_entity(&scene_file, "red crate", &move_to(0.0, 0.0, 0.0)).unwrap();
    assert_eq!(read_scene(&scene_file).unwrap().viewpoints, []);
}

#[test]
fn values_it_was_not_given_read_back_exactly() {
    let numbers = "[10478.273189198015, 1e-7, 1.7976931348623157e308]";
    let degrees = "[0.1, 33.333333333333336, -179.99999999999997]";
    let scene_file = save(
        "exact",
        &SCENE
            .replace("[5, 0, 0]", numbers)
            .replace("[0, 45, 0]", degrees)
            .replace("[3, 4, 11]", "[10000000.001, 9007199254740993, 5e-324]"),
    );
    let mut expected = read_scene(&scene_file).unwrap();
    assert_eq!(
        expected.entities[3].position,
        DVec3::new(10478.273189198015, 1e-7, f64::MAX)
    );
    for _ in 0..3 {
        change_entity(&scene_file, "red crate", &move_to(1.0, 2.0, 3.0)).unwrap();
    }
    expected.entities[RED_CRATE].position = DVec3::new(1.0, 2.0, 3.0);
    assert_eq!(read_scene(&scene_file).unwrap(), expected);
}

#[test]
fn moving_adds_decimals_exactly() {
    for (from, by, to) in [
        (0.1, 0.2, 0.3),
        (0.3, -0.1, 0.2),
        (-3.0, 3.0, 0.0),
        (1.005, 1000.0, 1001.005),
        (10_000_000.001, 0.1, 10_000_000.101),
        (1e-7, 1.0, 1.0000001),
    ] {
        let scene_file = save("decimals", SCENE);
        change_entity(&scene_file, "red crate", &move_to(from, 0.0, 0.0)).unwrap();
        let moved = change_entity(&scene_file, "red crate", &move_by(by, 0.0, 0.0)).unwrap();
        assert_eq!(moved.position.x, to, "{from} + {by}");
    }
}

#[test]
fn an_exact_id_wins_over_a_name() {
    let id = "g4t9w2k7m1x8q5zb";
    let scene_file = save(
        "id_wins",
        &SCENE.replace("\"red crate\"", &format!("\"{id}\"")),
    );
    let changed = change_entity(&scene_file, id, &move_to(0.0, 0.0, 0.0)).unwrap();
    assert_eq!(changed.name, "ground");
}

#[test]
fn a_shared_name_gives_each_match_and_writes_nothing() {
    let scene_file = save("shared_name", SCENE);
    let error = change_entity(&scene_file, "twin", &move_to(0.0, 0.0, 0.0)).unwrap_err();
    let EditError::SharedName(matches) = error else {
        panic!("{error:?}");
    };
    let Scene { entities, .. } = read_scene(&scene_file).unwrap();
    assert_eq!(matches, entities[3..]);
    assert_untouched(&scene_file, SCENE);

    let changed = change_entity(&scene_file, &matches[1].id, &move_to(0.0, 9.0, 0.0)).unwrap();
    assert_eq!(changed.id, matches[1].id);
}

#[test]
fn a_missing_entity_writes_nothing() {
    let scene_file = save("missing", SCENE);
    let error = change_entity(&scene_file, "crate", &move_to(0.0, 0.0, 0.0)).unwrap_err();
    assert!(matches!(error, EditError::NoSuchEntity { .. }), "{error:?}");
    assert_untouched(&scene_file, SCENE);
}

#[test]
fn a_model_has_no_size_or_color_to_change() {
    for change in [
        EntityChange {
            size: Some(DVec3::ONE),
            ..move_to(0.0, 0.0, 0.0)
        },
        EntityChange {
            srgb_color: Some([0, 0, 0]),
            ..Default::default()
        },
    ] {
        let scene_file = save("model_size", SCENE);
        let error = change_entity(&scene_file, "p7d2n5r8y1b6h3fj", &change).unwrap_err();
        let EditError::ModelHasNoSizeOrColor { name } = error else {
            panic!("{error:?}");
        };
        assert_eq!(name, "hut");
        assert_untouched(&scene_file, SCENE);
    }
}

#[test]
fn a_change_that_would_break_the_scene_writes_nothing() {
    for change in [
        move_by(f64::MAX, 0.0, 0.0),
        EntityChange {
            size: Some(DVec3::new(1.0, 0.0, 1.0)),
            ..Default::default()
        },
    ] {
        let json = SCENE.replace("[-3, 0.1, 1]", "[1.7976931348623157e308, 0, 0]");
        let scene_file = save("would_break", &json);
        let error = change_entity(&scene_file, "red crate", &change).unwrap_err();
        assert!(matches!(error, EditError::File(_)), "{error:?}");
        assert_untouched(&scene_file, &json);
    }
}

#[test]
fn a_broken_file_stays_as_it_was() {
    for json in [
        SCENE.replace("\"#5a8f4e\" },", "\"#5a8f4e\" }"),
        SCENE.replace("z6h1p8s4n7c2v5gr", "f2y7b5k9w3m8t1xq"),
        SCENE.replace("\"look_at\"", "\"look\""),
        SCENE.replace("\"format\": 1", "\"format\": 2"),
    ] {
        let scene_file = save("broken", &json);
        let error = change_entity(&scene_file, "red crate", &move_to(0.0, 0.0, 0.0)).unwrap_err();
        let EditError::File(problem) = error else {
            panic!("{error:?}");
        };
        let named = problem.contains(&scene_file.display().to_string());
        assert!(named, "{problem}");
        assert_untouched(&scene_file, &json);
    }
}

#[test]
fn a_missing_file_is_an_error() {
    let scene_file = save("no_file", SCENE).with_file_name("nowhere.json");
    let error = change_entity(&scene_file, "red crate", &move_to(0.0, 0.0, 0.0)).unwrap_err();
    let EditError::File(problem) = error else {
        panic!("{error:?}");
    };
    assert!(problem.contains("nowhere.json"), "{problem}");
    assert!(!scene_file.exists());
}

#[test]
fn a_read_only_file_is_an_error() {
    let scene_file = save("read_only", SCENE);
    let mut permissions = fs::metadata(&scene_file).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&scene_file, permissions).unwrap();
    let error = change_entity(&scene_file, "red crate", &move_to(0.0, 0.0, 0.0)).unwrap_err();
    assert!(matches!(error, EditError::File(_)), "{error:?}");
    assert_untouched(&scene_file, SCENE);
}

#[test]
fn keeps_the_files_permissions() {
    for mode in [0o600, 0o644, 0o666, 0o755] {
        let scene_file = save("permissions", SCENE);
        fs::set_permissions(&scene_file, fs::Permissions::from_mode(mode)).unwrap();
        change_entity(&scene_file, "red crate", &move_to(0.0, 0.0, 0.0)).unwrap();
        let kept = fs::metadata(&scene_file).unwrap().permissions().mode();
        assert_eq!(kept & 0o777, mode);
    }
}

#[test]
fn a_link_still_points_at_the_changed_file() {
    let scene_file = save("link", SCENE);
    let link = save("link_to_it", SCENE);
    fs::remove_file(&link).unwrap();
    symlink("../link/scene.json", &link).unwrap();
    let changed = change_entity(&link, "red crate", &move_to(0.0, 7.0, 0.0)).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(
        read_scene(&scene_file).unwrap().entities[RED_CRATE],
        changed
    );
    assert_nothing_left_behind(&scene_file);
    assert_nothing_left_behind(&link);
}
