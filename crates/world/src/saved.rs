use std::{collections::HashSet, error::Error};

use glam::{DQuat, DVec3, EulerRot};
use serde::{Deserialize, Deserializer, de};

use crate::{Entity, Form, Scene, Viewpoint};

const FORMAT: u64 = 1;

#[derive(Deserialize)]
struct FormatCheck {
    #[serde(rename = "format", deserialize_with = "check_format")]
    _format: (),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedScene<'a> {
    #[serde(rename = "format")]
    _format: u64,
    #[serde(borrow)]
    entities: Vec<SavedEntity<'a>>,
    viewpoints: Vec<SavedViewpoint>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEntity<'a> {
    id: &'a str,
    name: String,
    shape: Option<SavedShape>,
    size: Option<[f64; 3]>,
    color: Option<&'a str>,
    model: Option<String>,
    position: [f64; 3],
    #[serde(default)]
    rotation: [f64; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum SavedShape {
    Box,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedViewpoint {
    name: String,
    position: [f64; 3],
    look_at: [f64; 3],
}

pub fn parse(json: &str) -> Result<Scene, Box<dyn Error>> {
    // A newer format may have fields this program would call mistakes, so its version is read first.
    serde_json::from_str::<FormatCheck>(json)?;
    let saved: SavedScene = serde_json::from_str(json)?;

    let mut ids: HashSet<&str> = HashSet::new();
    let mut entities = Vec::new();
    for entity in saved.entities {
        let id = entity.id;
        if let Some(first) = ids.get(id) {
            return Err(format!(
                "the ID `{id}` at line {} is already used at line {}. Here's a fresh one: {}",
                line_of(id, json),
                line_of(first, json),
                fresh_id()?
            )
            .into());
        }
        ids.insert(id);
        entities.push(Entity {
            id: id.to_owned(),
            form: form(&entity, json)?,
            name: entity.name,
            position: DVec3::from(entity.position),
            rotation: rotation(entity.rotation),
        });
    }
    let viewpoints = saved
        .viewpoints
        .into_iter()
        .map(|viewpoint| Viewpoint {
            name: viewpoint.name,
            position: DVec3::from(viewpoint.position),
            look_at: DVec3::from(viewpoint.look_at),
        })
        .collect();
    Ok(Scene {
        entities,
        viewpoints,
    })
}

fn check_format<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    let format = u64::deserialize(deserializer)?;
    if format == FORMAT {
        return Ok(());
    }
    Err(de::Error::custom(format!(
        "this program reads scene format {FORMAT}, but the file is format {format}"
    )))
}

fn form(entity: &SavedEntity, json: &str) -> Result<Form, String> {
    match (&entity.shape, entity.size, entity.color, &entity.model) {
        (Some(SavedShape::Box), Some(size), Some(color), None) => Ok(Form::Box {
            size: DVec3::from(size),
            srgb_color: parse_color(color).ok_or_else(|| {
                format!(
                    "`{color}` at line {} isn't a colour like `#5a8f4e`",
                    line_of(color, json)
                )
            })?,
        }),
        (None, None, None, Some(model)) => Ok(Form::Model(model.clone())),
        _ => Err(format!(
            "`{}` at line {} needs either a shape with a size and color, or a model alone",
            entity.name,
            line_of(entity.id, json)
        )),
    }
}

fn parse_color(color: &str) -> Option<[u8; 3]> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

/// The turn comes first, then the tilt, then the roll, each about the entity's own axes.
fn rotation(degrees: [f64; 3]) -> DQuat {
    let [tilt, turn, roll] = degrees.map(f64::to_radians);
    DQuat::from_euler(EulerRot::YXZ, turn, tilt, roll)
}

/// `value` must be a slice of `json`.
fn line_of(value: &str, json: &str) -> usize {
    let start = value.as_ptr().addr() - json.as_ptr().addr();
    1 + json[..start].matches('\n').count()
}

fn fresh_id() -> Result<String, getrandom::Error> {
    const CHARACTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(bytes
        .map(|byte| char::from(CHARACTERS[usize::from(byte) % CHARACTERS.len()]))
        .iter()
        .collect())
}
