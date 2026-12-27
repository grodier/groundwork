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
    #[serde(default, deserialize_with = "parse_color")]
    color: Option<[u8; 3]>,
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
    serde_json::from_str::<FormatCheck>(json)?;
    let saved: SavedScene = serde_json::from_str(json)?;

    let mut ids = HashSet::new();
    let mut entities = Vec::new();
    for entity in saved.entities {
        let id = entity.id;
        let problem = if !is_id(id) {
            Some("isn't 16 lowercase letters and digits".to_owned())
        } else {
            ids.replace(id)
                .map(|first| format!("is already used at line {}", line_of(first, json)))
        };
        if let Some(problem) = problem {
            return Err(format!(
                "the ID `{id}` at line {} {problem}. Here's a fresh one: {}",
                line_of(id, json),
                fresh_id()?
            )
            .into());
        }
        entities.push(Entity {
            id: id.to_owned(),
            form: form(&entity, json)?,
            name: entity.name,
            position: DVec3::from(entity.position),
            rotation: quaternion_from_degrees(entity.rotation),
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
        (Some(SavedShape::Box), Some(size), Some(srgb_color), None) => Ok(Form::Box {
            size: DVec3::from(size),
            srgb_color,
        }),
        (None, None, None, Some(model)) => Ok(Form::Model(model.clone())),
        _ => Err(format!(
            "`{}` at line {} needs either a shape with a size and color, or a model alone",
            entity.name,
            line_of(entity.id, json)
        )),
    }
}

fn parse_color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<[u8; 3]>, D::Error> {
    let color = String::deserialize(deserializer)?;
    let digits = color.strip_prefix('#').filter(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    });
    let Some(Ok(rgb)) = digits.map(|digits| u32::from_str_radix(digits, 16)) else {
        return Err(de::Error::custom(format!(
            "`{color}` isn't a colour like `#5a8f4e`"
        )));
    };
    let [_, red, green, blue] = rgb.to_be_bytes();
    Ok(Some([red, green, blue]))
}

fn quaternion_from_degrees(degrees: [f64; 3]) -> DQuat {
    let [tilt, turn, roll] = degrees.map(f64::to_radians);
    DQuat::from_euler(EulerRot::YXZ, turn, tilt, roll)
}

fn line_of(slice_of_json: &str, json: &str) -> usize {
    let start = slice_of_json.as_ptr().addr() - json.as_ptr().addr();
    1 + json[..start].matches('\n').count()
}

fn is_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

fn fresh_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(bytes
        .iter()
        .filter_map(|byte| char::from_digit(u32::from(byte % 36), 36))
        .collect())
}
