mod edit;
mod saved;

use std::{error::Error, fs, path::Path};

use glam::{DQuat, DVec3};

pub use edit::{
    EditError, EntityChange, NewEntity, NewPosition, add_entity, change_entity, remove_entity,
};
pub use saved::{Shape, parse_srgb_color};

/// Lengths are in metres, and Y is up.
#[derive(Debug, PartialEq)]
pub struct Scene {
    pub entities: Vec<Entity>,
    pub viewpoints: Vec<Viewpoint>,
}

#[derive(Debug, PartialEq)]
pub struct Entity {
    pub id: String,
    pub name: String,
    pub appearance: Appearance,
    /// The centre of a shape's base, or a model's own origin.
    pub position: DVec3,
    pub rotation: DQuat,
}

#[derive(Debug, PartialEq)]
pub enum Appearance {
    Box {
        size: DVec3,
        srgb_color: [u8; 3],
    },
    Model {
        /// Relative to the scene file.
        path: String,
    },
}

#[derive(Debug, PartialEq)]
pub struct Viewpoint {
    pub name: String,
    pub position: DVec3,
    pub look_at: DVec3,
}

pub fn read_scene(path: &Path) -> Result<Scene, Box<dyn Error>> {
    let json = fs::read_to_string(path)
        .map_err(|error| format!("Couldn't read {}: {error}", path.display()))?;
    let (_, scene) = saved::parse(&json).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(scene)
}
