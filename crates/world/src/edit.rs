use std::{
    error::Error,
    ffi::OsString,
    fmt::Display,
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use glam::DVec3;

use crate::{
    Entity, Scene,
    saved::{self, SavedColor, SavedEntity, SavedScene},
};

/// What to change about an entity. `None` leaves a value as it is.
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

/// Why an edit wasn't made. The scene file is as it was.
#[derive(Debug)]
pub enum EditError {
    NoSuchEntity,
    SharedName(Vec<Entity>),
    ModelHasNoSizeOrColor {
        name: String,
    },
    /// What went wrong, naming the file.
    File(String),
}

/// Waits for other edits in the same folder to finish, so edits made at the same time all last.
/// An exact ID wins over a name.
pub fn change_entity(
    scene_file: &Path,
    id_or_name: &str,
    change: &EntityChange,
) -> Result<Entity, EditError> {
    let file = LockedFile::open(scene_file)?;
    let json = file.read()?;
    let (mut saved, scene) =
        saved::parse(&json).map_err(|error| format!("{}: {error}", scene_file.display()))?;
    let index = find_entity(scene.entities, id_or_name)?;
    change.apply_to(&mut saved.entities[index])?;
    let mut entities = file.replace(&saved)?.entities;
    Ok(entities.swap_remove(index))
}

impl From<String> for EditError {
    fn from(problem: String) -> Self {
        Self::File(problem)
    }
}

fn find_entity(entities: Vec<Entity>, id_or_name: &str) -> Result<usize, EditError> {
    if let Some(index) = entities.iter().position(|entity| entity.id == id_or_name) {
        return Ok(index);
    }
    let (indices, matches): (Vec<usize>, Vec<Entity>) = entities
        .into_iter()
        .enumerate()
        .filter(|(_, entity)| entity.name == id_or_name)
        .unzip();
    match indices[..] {
        [] => Err(EditError::NoSuchEntity),
        [index] => Ok(index),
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
    fn open(given_path: &'a Path) -> Result<Self, String> {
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
            remove_what_a_killed_command_left(&next_version_path)?;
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

    fn read(&self) -> Result<String, String> {
        fs::read_to_string(&self.real_path)
            .map_err(|error| could_not("read", self.given_path, error))
    }

    fn replace(&self, saved: &SavedScene) -> Result<Scene, String> {
        let replaced = self.try_to_replace(saved);
        if replaced.is_err() {
            let _ = fs::remove_file(&self.next_version_path);
        }
        replaced.map_err(|error| could_not("save", self.given_path, error))
    }

    fn try_to_replace(&self, saved: &SavedScene) -> Result<Scene, Box<dyn Error>> {
        let permissions = fs::metadata(&self.real_path)?.permissions();
        if permissions.readonly() {
            return Err("it's read-only".into());
        }
        let json = saved.to_json()?;
        let (_, scene) = saved::parse(&json)
            .map_err(|error| format!("the result couldn't be read back: {error}"))?;

        let mut next_file = File::create_new(&self.next_version_path)?;
        next_file.set_permissions(permissions)?;
        next_file.write_all(json.as_bytes())?;
        fs::rename(&self.next_version_path, &self.real_path)?;
        Ok(scene)
    }
}

fn could_not(verb: &str, scene_file: &Path, error: impl Display) -> String {
    format!("Couldn't {verb} {}: {error}", scene_file.display())
}

fn remove_what_a_killed_command_left(next_version_path: &Path) -> io::Result<()> {
    match fs::remove_file(next_version_path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
