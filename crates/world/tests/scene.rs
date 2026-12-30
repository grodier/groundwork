use std::{f64::consts::FRAC_1_SQRT_2, fs, path::Path};

use glam::{DQuat, DVec3};
use world::{Appearance, Entity, Scene, Viewpoint, read_scene};

const SAMPLE: &str = r##"{
  "format": 1,
  "entities": [
    { "id": "k3v9x2m7q4t8w1zc", "name": "ground", "shape": "box",
      "position": [0, -1, 0], "size": [200, 1, 200], "color": "#5a8f4e" },
    { "id": "p7d2n5r8y1b6h3fj", "name": "hut", "model": "models/hut.glb",
      "position": [12, 0, -4], "rotation": [0, 45, 0] }
  ],
  "viewpoints": [
    { "name": "start", "position": [0, 2, 10], "look_at": [0, 1, 0] }
  ]
}
"##;

fn read(test: &str, json: &str) -> Result<Scene, String> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}.json"));
    fs::write(&path, json).unwrap();
    read_scene(&path).map_err(|error| {
        let error = error.to_string();
        let problem = error.strip_prefix(&format!("{}: ", path.display()));
        problem.expect(&error).to_owned()
    })
}

#[track_caller]
fn assert_error(test: &str, json: &str, parts: &[&str]) {
    let error = read(test, json).unwrap_err();
    for part in parts {
        assert!(error.contains(part), "{error}");
    }
}

fn sample_with(from: &str, to: &str) -> String {
    assert!(SAMPLE.contains(from));
    SAMPLE.replacen(from, to, 1)
}

#[test]
fn reads_everything_in_a_scene() {
    let mut scene = read("everything", SAMPLE).unwrap();
    let rotation = scene.entities[1].rotation;
    scene.entities[1].rotation = DQuat::IDENTITY;
    assert_eq!(
        scene,
        Scene {
            entities: vec![
                Entity {
                    id: "k3v9x2m7q4t8w1zc".into(),
                    name: "ground".into(),
                    appearance: Appearance::Box {
                        size: DVec3::new(200.0, 1.0, 200.0),
                        srgb_color: [90, 143, 78],
                    },
                    position: DVec3::new(0.0, -1.0, 0.0),
                    rotation: DQuat::IDENTITY,
                },
                Entity {
                    id: "p7d2n5r8y1b6h3fj".into(),
                    name: "hut".into(),
                    appearance: Appearance::Model {
                        path: "models/hut.glb".into()
                    },
                    position: DVec3::new(12.0, 0.0, -4.0),
                    rotation: DQuat::IDENTITY,
                },
            ],
            viewpoints: vec![Viewpoint {
                name: "start".into(),
                position: DVec3::new(0.0, 2.0, 10.0),
                look_at: DVec3::new(0.0, 1.0, 0.0),
            }],
        }
    );
    let turned = DVec3::new(FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2);
    assert!((rotation * DVec3::Z).abs_diff_eq(turned, 1e-12));
}

#[test]
fn turns_then_tilts_then_rolls() {
    for (rotation, nose, top) in [
        ("[0, 90, 0]", DVec3::X, DVec3::Y),
        ("[90, 90, 0]", DVec3::NEG_Y, DVec3::X),
        ("[90, 90, 90]", DVec3::NEG_Y, DVec3::Z),
    ] {
        let scene = read("turns", &sample_with("[0, 45, 0]", rotation)).unwrap();
        let entity = scene.entities[1].rotation;
        assert!((entity * DVec3::Z).abs_diff_eq(nose, 1e-12), "{rotation}");
        assert!((entity * DVec3::Y).abs_diff_eq(top, 1e-12), "{rotation}");
    }
}

#[test]
fn keeps_a_millimetre_far_from_the_centre() {
    let scene = read("far", &sample_with("[12, 0, -4]", "[10000000.001, 0, -4]")).unwrap();
    assert_eq!(scene.entities[1].position.x, 10_000_000.001);
}

#[test]
fn allows_a_repeated_name() {
    let scene = read("name", &sample_with("\"hut\"", "\"ground\"")).unwrap();
    assert_eq!(scene.entities[0].name, scene.entities[1].name);
}

#[test]
fn broken_json_is_an_error() {
    let json = sample_with("\"#5a8f4e\" },", "\"#5a8f4e\" }");
    assert_error("broken", &json, &["expected `,` or `]` at line 6 "]);
}

#[test]
fn a_misspelled_field_is_an_error() {
    for (from, to, line) in [
        ("\"viewpoints\"", "\"viewpoint\"", "line 9 "),
        ("\"color\"", "\"colour\"", "line 5 "),
        ("\"look_at\"", "\"look\"", "line 10 "),
    ] {
        let problem = format!("unknown field `{}`", to.trim_matches('"'));
        assert_error("misspelled", &sample_with(from, to), &[&problem, line]);
    }
}

#[test]
fn a_repeated_id_offers_a_fresh_one() {
    let json = sample_with("p7d2n5r8y1b6h3fj", "k3v9x2m7q4t8w1zc");
    let mut fresh_ids = Vec::new();
    for _ in 0..2 {
        let error = read("repeated", &json).unwrap_err();
        let (problem, fresh_id) = error.rsplit_once(' ').unwrap();
        assert_eq!(
            problem,
            "the ID `k3v9x2m7q4t8w1zc` at line 6 is already used at line 4. Here's a fresh one:"
        );
        read("pasted", &sample_with("p7d2n5r8y1b6h3fj", fresh_id)).unwrap();
        fresh_ids.push(fresh_id.to_owned());
    }
    assert_ne!(fresh_ids[0], fresh_ids[1]);
}

#[test]
fn an_id_is_16_lowercase_letters_and_digits() {
    for id in [
        "",
        "hut",
        "p7d2n5r8y1b6h3fjk",
        "P7D2N5R8Y1B6H3FJ",
        "p7d2n5r8-1b6h3fj",
        "p7d2n5r8y1b6h3é",
    ] {
        let problem = format!(
            "the ID `{id}` at line 6 isn't 16 lowercase letters and digits. Here's a fresh one: "
        );
        assert_error("id", &sample_with("p7d2n5r8y1b6h3fj", id), &[&problem]);
    }
}

#[test]
fn an_unknown_format_comes_before_any_other_error() {
    let version_2 = sample_with("\"format\": 1", "\"format\": 2");
    let version_2_last =
        sample_with("\"format\": 1,", "").replace("  ]\n}", "  ],\n\"format\": 2 }");
    for json in [
        version_2.replace("\"color\"", "\"material\""),
        version_2.replace("p7d2n5r8y1b6h3fj", "k3v9x2m7q4t8w1zc"),
        version_2.replace("] }", "]"),
        version_2_last.replace("\"color\"", "\"material\""),
    ] {
        assert_error(
            "format",
            &json,
            &["this program reads scene format 1, but the file is format 2 at line "],
        );
    }
}

#[test]
fn an_entity_is_a_shape_or_a_model() {
    for (from, to, problem) in [
        (
            "\"shape\"",
            "\"model\": \"a.glb\", \"shape\"",
            "`ground` at line 4 needs either",
        ),
        (
            "\"model\": \"models/hut.glb\",",
            "",
            "`hut` at line 6 needs either",
        ),
        (
            "\"size\": [200, 1, 200],",
            "",
            "`ground` at line 4 needs either",
        ),
        ("\"#5a8f4e\"", "null", "`ground` at line 4 needs either"),
        ("\"box\"", "\"sphere\"", "unknown variant `sphere`"),
    ] {
        assert_error("appearance", &sample_with(from, to), &[problem]);
    }
}

#[test]
fn a_size_is_above_zero_in_every_direction() {
    for size in ["[0, 1, 200]", "[200, -1, 200]", "[200, 1, -0.5]"] {
        let error = read("size", &sample_with("[200, 1, 200]", size)).unwrap_err();
        assert_eq!(
            error, "`ground` at line 4 needs a size above zero in every direction",
            "{size}"
        );
    }
}

#[test]
fn a_color_is_six_hex_digits() {
    for color in ["green", "#5a8f4", "#5a8f4g", "#+a8f4e", "5a8f4e"] {
        let problem = format!("`{color}` isn't a colour like `#5a8f4e` at line 5 ");
        assert_error("color", &sample_with("#5a8f4e", color), &[&problem]);
    }
}

#[test]
fn names_a_file_it_cannot_read() {
    let error = read_scene(Path::new("/nowhere/a.json")).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("Couldn't read /nowhere/a.json: "),
        "{error}"
    );
}
