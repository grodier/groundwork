use std::{
    collections::HashSet,
    error::Error,
    ffi::OsString,
    fmt::Display,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use glam::DVec3;

use crate::{
    Entity, Scene,
    saved::{self, SavedColor, SavedEntity, SavedScene, Shape},
};

#[derive(Debug, PartialEq)]
pub struct NewEntity {
    /// Without one, it's named after its shape, with a number if that name is taken.
    pub name: Option<String>,
    pub shape: Shape,
    pub position: DVec3,
    /// Tilt, turn and roll, as in a scene file.
    pub rotation_degrees: Option<DVec3>,
    pub size: DVec3,
    pub srgb_color: [u8; 3],
}

#[derive(Debug, Default, PartialEq)]
pub struct EntityChange {
    pub position: Option<NewPosition>,
    /// Tilt, turn and roll, as in a scene file.
    pub rotation_degrees: Option<DVec3>,
    pub size: Option<DVec3>,
    pub srgb_color: Option<[u8; 3]>,
    pub name: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum NewPosition {
    At(DVec3),
    MovedBy(DVec3),
}

/// The scene file is as it was.
#[derive(Debug)]
pub enum EditError {
    NoSuchEntity {
        id_or_name: String,
    },
    SharedName(Vec<Entity>),
    ModelHasNoSizeOrColor {
        name: String,
    },
    /// What went wrong, naming the file.
    File(String),
}

/// Waits for other edits in the same folder to finish, so edits made at the same time all last.
pub fn add_entity(scene_file: &Path, new: &NewEntity) -> Result<Entity, EditError> {
    let id = saved::fresh_id().map_err(|error| could_not("save", scene_file, error))?;
    let file = LockedFile::open(scene_file)?;
    loop {
        let json = file.read()?;
        let (mut saved, scene) = file.parse(&json)?;
        let index = scene.entities.len();
        saved.entities.push(SavedEntity {
            id: &id,
            name: new
                .name
                .clone()
                .unwrap_or_else(|| free_name(new.shape, &scene.entities)),
            shape: Some(new.shape),
            model: None,
            position: new.position.into(),
            rotation: new.rotation_degrees.map(DVec3::into),
            size: Some(new.size.into()),
            color: Some(SavedColor(new.srgb_color)),
        });
        if let Some(mut scene) = file.replace_unless_edited(&json, &saved)? {
            return Ok(scene.entities.swap_remove(index));
        }
    }
}

fn free_name(shape: Shape, entities: &[Entity]) -> String {
    let taken: HashSet<&str> = entities.iter().map(|entity| entity.name.as_str()).collect();
    let mut name = shape.name().to_owned();
    let mut number = 1;
    while taken.contains(name.as_str()) {
        number += 1;
        name = format!("{} {number}", shape.name());
    }
    name
}

/// Takes turns with other edits and picks the entity as `change_entity` does.
pub fn remove_entity(scene_file: &Path, id_or_name: &str) -> Result<Entity, EditError> {
    let file = LockedFile::open(scene_file)?;
    loop {
        let json = file.read()?;
        let (mut saved, scene) = file.parse(&json)?;
        let (index, removed) = find_entity(scene.entities, id_or_name)?;
        saved.entities.remove(index);
        if file.replace_unless_edited(&json, &saved)?.is_some() {
            return Ok(removed);
        }
    }
}

/// Waits for other edits in the same folder to finish, so edits made at the same time all last.
/// An exact ID wins over a name.
pub fn change_entity(
    scene_file: &Path,
    id_or_name: &str,
    change: &EntityChange,
) -> Result<Entity, EditError> {
    let file = LockedFile::open(scene_file)?;
    loop {
        let json = file.read()?;
        let (mut saved, scene) = file.parse(&json)?;
        let (index, _) = find_entity(scene.entities, id_or_name)?;
        change.apply_to(&mut saved.entities[index])?;
        if let Some(mut changed) = file.replace_unless_edited(&json, &saved)? {
            return Ok(changed.entities.swap_remove(index));
        }
    }
}

fn find_entity(mut entities: Vec<Entity>, id_or_name: &str) -> Result<(usize, Entity), EditError> {
    if let Some(index) = entities.iter().position(|entity| entity.id == id_or_name) {
        return Ok((index, entities.swap_remove(index)));
    }
    let (indices, mut matches): (Vec<usize>, Vec<Entity>) = entities
        .into_iter()
        .enumerate()
        .filter(|(_, entity)| entity.name == id_or_name)
        .unzip();
    match indices[..] {
        [] => Err(EditError::NoSuchEntity {
            id_or_name: id_or_name.to_owned(),
        }),
        [index] => Ok((index, matches.swap_remove(0))),
        _ => Err(EditError::SharedName(matches)),
    }
}

impl EntityChange {
    fn apply_to(&self, entity: &mut SavedEntity) -> Result<(), EditError> {
        if entity.model.is_some() && (self.size.is_some() || self.srgb_color.is_some()) {
            return Err(EditError::ModelHasNoSizeOrColor {
                name: entity.name.clone(),
            });
        }
        match self.position {
            Some(NewPosition::At(position)) => entity.position = position.into(),
            Some(NewPosition::MovedBy(offset)) => {
                for (coordinate, distance) in entity.position.iter_mut().zip(offset.to_array()) {
                    *coordinate = add_without_extra_decimals(*coordinate, distance);
                }
            }
            None => {}
        }
        if let Some(degrees) = self.rotation_degrees {
            entity.rotation = Some(degrees.into());
        }
        if let Some(size) = self.size {
            entity.size = Some(size.into());
        }
        if let Some(srgb_color) = self.srgb_color {
            entity.color = Some(SavedColor(srgb_color));
        }
        if let Some(name) = &self.name {
            entity.name.clone_from(name);
        }
        Ok(())
    }
}

fn add_without_extra_decimals(a: f64, b: f64) -> f64 {
    let decimal_places = |number: f64| {
        let digits = number.to_string();
        digits.split_once('.').map_or(0, |(_, places)| places.len())
    };
    let places = decimal_places(a).max(decimal_places(b));
    let sum = a + b;
    format!("{sum:.places$}").parse().unwrap_or(sum)
}

struct LockedFile<'a> {
    given_path: &'a Path,
    real_path: PathBuf,
    next_version_path: PathBuf,
    _locked_folder: File,
}

impl<'a> LockedFile<'a> {
    fn open(given_path: &'a Path) -> Result<Self, EditError> {
        let real_path = given_path
            .canonicalize()
            .map_err(|error| could_not("read", given_path, error))?;
        let mut next_version_name = OsString::from(".");
        next_version_name.push(real_path.file_name().unwrap_or_default());
        next_version_name.push(".next");
        let next_version_path = real_path.with_file_name(next_version_name);

        let lock_folder = || {
            let folder = File::open(real_path.parent().unwrap_or(&real_path))?;
            folder.lock()?;
            Ok(folder)
        };
        let locked_folder =
            lock_folder().map_err(|error: io::Error| could_not("save", given_path, error))?;
        Ok(Self {
            given_path,
            real_path,
            next_version_path,
            _locked_folder: locked_folder,
        })
    }

    fn read(&self) -> Result<String, EditError> {
        fs::read_to_string(&self.real_path)
            .map_err(|error| could_not("read", self.given_path, error))
    }

    fn parse<'json>(&self, json: &'json str) -> Result<(SavedScene<'json>, Scene), EditError> {
        saved::parse(json)
            .map_err(|error| EditError::File(format!("{}: {error}", self.given_path.display())))
    }

    fn replace_unless_edited(
        &self,
        json_before: &str,
        saved: &SavedScene,
    ) -> Result<Option<Scene>, EditError> {
        let replaced = self.try_to_replace(json_before, saved);
        if !matches!(replaced, Ok(Some(_))) {
            let _ = fs::remove_file(&self.next_version_path);
        }
        replaced.map_err(|error| could_not("save", self.given_path, error))
    }

    fn try_to_replace(
        &self,
        json_before: &str,
        saved: &SavedScene,
    ) -> Result<Option<Scene>, Box<dyn Error>> {
        let permissions = fs::metadata(&self.real_path)?.permissions();
        if permissions.readonly() {
            return Err("it's read-only".into());
        }
        let json = saved.to_json()?;
        let (_, scene) = saved::parse(&json)
            .map_err(|error| format!("the result couldn't be read back: {error}"))?;

        let mut next_version = File::create(&self.next_version_path)?;
        next_version.set_permissions(permissions)?;
        next_version.write_all(json.as_bytes())?;
        next_version.sync_all()?;
        if fs::read(&self.real_path)? != json_before.as_bytes() {
            return Ok(None);
        }
        fs::rename(&self.next_version_path, &self.real_path)?;
        Ok(Some(scene))
    }
}

fn could_not(verb: &str, scene_file: &Path, error: impl Display) -> EditError {
    EditError::File(format!("Couldn't {verb} {}: {error}", scene_file.display()))
}
