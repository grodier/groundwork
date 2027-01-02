use std::{
    collections::HashSet,
    error::Error,
    io::{self, Write},
};

use glam::{DQuat, DVec3, EulerRot};
use serde::{Deserialize, Serialize};
use serde_json::ser::{Formatter, Serializer};

use crate::{Appearance, Entity, Scene, Viewpoint};

const FORMAT_VERSION: u64 = 1;

#[derive(Deserialize)]
struct FormatCheck {
    #[serde(rename = "format")]
    _format: KnownFormat,
}

#[derive(Deserialize)]
#[serde(try_from = "u64")]
struct KnownFormat;

impl TryFrom<u64> for KnownFormat {
    type Error = String;

    fn try_from(version: u64) -> Result<Self, String> {
        if version == FORMAT_VERSION {
            return Ok(Self);
        }
        Err(format!(
            "this program reads scene format {FORMAT_VERSION}, but the file is format {version}"
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedScene<'a> {
    #[serde(rename = "format")]
    _format: KnownFormat,
    #[serde(borrow)]
    pub entities: Vec<SavedEntity<'a>>,
    viewpoints: Vec<SavedViewpoint>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedEntity<'a> {
    pub id: &'a str,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub position: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<SavedColor>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Box,
}

impl Shape {
    pub const ALL: [Self; 1] = [Self::Box];

    pub fn name(self) -> &'static str {
        match self {
            Self::Box => "box",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SavedColor(pub [u8; 3]);

impl TryFrom<String> for SavedColor {
    type Error = String;

    fn try_from(color: String) -> Result<Self, String> {
        parse_srgb_color(&color).map(Self)
    }
}

impl From<SavedColor> for String {
    fn from(SavedColor([red, green, blue]): SavedColor) -> Self {
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}

pub fn parse_srgb_color(color: &str) -> Result<[u8; 3], String> {
    let rgb = color
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()))
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("`{color}` isn't a colour like `#5a8f4e`"))?;
    let [_, red, green, blue] = rgb.to_be_bytes();
    Ok([red, green, blue])
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedViewpoint {
    name: String,
    position: [f64; 3],
    look_at: [f64; 3],
}

pub fn parse(json: &str) -> Result<(SavedScene<'_>, Scene), Box<dyn Error>> {
    serde_json::from_str::<FormatCheck>(json)?;
    let saved: SavedScene = serde_json::from_str(json)?;
    let scene = saved.to_scene(json)?;
    Ok((saved, scene))
}

impl SavedScene<'_> {
    fn to_scene(&self, json: &str) -> Result<Scene, Box<dyn Error>> {
        let mut ids = HashSet::new();
        let mut entities = Vec::new();
        for entity in &self.entities {
            let id = entity.id;
            let problem = if !is_id(id) {
                Some("isn't 16 lowercase letters and digits".to_owned())
            } else {
                ids.replace(id)
                    .map(|first| format!("is already used at line {}", line_number_of(first, json)))
            };
            if let Some(problem) = problem {
                return Err(format!(
                    "the ID `{id}` at line {} {problem}. Here's a fresh one: {}",
                    line_number_of(id, json),
                    fresh_id()?
                )
                .into());
            }
            entities.push(Entity {
                id: id.to_owned(),
                name: entity.name.clone(),
                appearance: appearance(entity, json)?,
                position: DVec3::from(entity.position),
                rotation: quaternion_from_degrees(entity.rotation.unwrap_or_default()),
            });
        }
        let viewpoints = self
            .viewpoints
            .iter()
            .map(|viewpoint| Viewpoint {
                name: viewpoint.name.clone(),
                position: DVec3::from(viewpoint.position),
                look_at: DVec3::from(viewpoint.look_at),
            })
            .collect();
        Ok(Scene {
            entities,
            viewpoints,
        })
    }

    pub fn to_json(&self) -> Result<String, Box<dyn Error>> {
        Ok(format!(
            "{{
  \"format\": {FORMAT_VERSION},
  \"entities\": {},
  \"viewpoints\": {}
}}
",
            one_to_a_line(&self.entities)?,
            one_to_a_line(&self.viewpoints)?
        ))
    }
}

fn one_to_a_line(items: &[impl Serialize]) -> Result<String, Box<dyn Error>> {
    if items.is_empty() {
        return Ok("[]".to_owned());
    }
    let mut lines = Vec::new();
    for item in items {
        let mut line = Vec::new();
        item.serialize(&mut Serializer::with_formatter(&mut line, LineFormatter))?;
        lines.push(String::from_utf8(line)?);
    }
    Ok(format!("[\n    {}\n  ]", lines.join(",\n    ")))
}

struct LineFormatter;

impl Formatter for LineFormatter {
    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b"{ ")
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b" }")
    }

    fn begin_object_key<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        writer.write_all(if first { b"" } else { b", " })
    }

    fn begin_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }

    fn begin_array_value<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        writer.write_all(if first { b"" } else { b", " })
    }

    fn write_f64<W: ?Sized + Write>(&mut self, writer: &mut W, number: f64) -> io::Result<()> {
        write!(writer, "{number}")
    }
}

fn appearance(entity: &SavedEntity, json: &str) -> Result<Appearance, String> {
    match (&entity.shape, entity.size, &entity.color, &entity.model) {
        (Some(Shape::Box), Some(size), Some(_), None)
            if size.iter().any(|&length| length <= 0.0) =>
        {
            Err(format!(
                "`{}` at line {} needs a size above zero in every direction",
                entity.name,
                line_number_of(entity.id, json)
            ))
        }
        (Some(Shape::Box), Some(size), Some(color), None) => Ok(Appearance::Box {
            size: DVec3::from(size),
            srgb_color: color.0,
        }),
        (None, None, None, Some(path)) => Ok(Appearance::Model { path: path.clone() }),
        _ => Err(format!(
            "`{}` at line {} needs either a shape with a size and color, or a model alone",
            entity.name,
            line_number_of(entity.id, json)
        )),
    }
}

fn quaternion_from_degrees(degrees: [f64; 3]) -> DQuat {
    let [tilt, turn, roll] = degrees.map(f64::to_radians);
    DQuat::from_euler(EulerRot::YXZ, turn, tilt, roll)
}

fn line_number_of(slice_of_json: &str, json: &str) -> usize {
    let start = slice_of_json.as_ptr().addr() - json.as_ptr().addr();
    1 + json[..start].matches('\n').count()
}

fn is_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

pub fn fresh_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(bytes
        .iter()
        .filter_map(|byte| char::from_digit(u32::from(byte % 36), 36))
        .collect())
}
