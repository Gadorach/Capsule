use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::binding::ProjectileBinding;
use super::chain::ChainBinding;
use super::launch_binding::LaunchBinding;
use super::part_binding::PartBinding;
use super::scene_binding::SceneBinding;
use super::sight_binding::SightBinding;
use super::{BorgKind, FusionBinding, ImportError};
use crate::definition::DefinitionKind;
use crate::definition::borg::attack::AttackPlan;
use crate::definition::borg::combat::{GunDefinition, OpeningDefinition};
use crate::definition::common::DefinitionId;
use crate::layer::{DefinitionKey, Layer, LayerStack, typed_table};

const BINDINGS_EXTENSION: &str = "toml";
/// Folder of what several borgs do alike, whose files only serve as bases.
const SHARED_FOLDER: &str = "shared";
/// Name of the files of the borgs in the errors.
const LAYER_NAME: &str = "import";

/// What the tables of the disc do not tell about one borg.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OwnBorgBindings {
    /// What it shows besides the parts the list of the disc gives it, or instead of those of the same name.
    pub parts: BTreeMap<String, PartBinding>,
    /// Record of the jet that each of these parts carries, by the name of the part.
    pub part_jets: BTreeMap<String, u32>,
    /// Its joints that hang one from another and swing as it moves, by the name of their chain.
    pub chains: BTreeMap<String, ChainBinding>,
    /// Frame of the movement its model keeps for its body that it always shows, instead of its first materials.
    pub body_frame: Option<f32>,
    /// How far from its middle it rests on the ground, to its sides then ahead, when its body leans with the ground.
    pub support: Option<[f32; 2]>,
    /// Its actions, by role.
    /// They replace the plain attacks.
    pub actions: BTreeMap<String, DefinitionId>,
    /// What it does all the time besides its actions, in order.
    pub routines: Vec<DefinitionId>,
    /// Joints whose movement its routines follow.
    pub measured_joints: Vec<usize>,
    /// Sequence of each attack.
    /// They replace the attacks found among its sequences.
    pub attacks: BTreeMap<String, String>,
    /// Times that each of its sequences goes on past a last step, once its attack lets it, by its name.
    pub continuations: BTreeMap<String, u32>,
    /// Group of its scripts that its movements come from, instead of the first one.
    pub movement_group: u8,
    /// Script of the movements each sequence that only it has comes from.
    pub movement_sequences: BTreeMap<String, usize>,
    /// What it only plays in some scenes, by what the names of these sequences begin with.
    pub scenes: BTreeMap<String, SceneBinding>,
    /// Its attacks told as stages, by role.
    pub plans: BTreeMap<String, AttackPlan>,
    /// Guns that turn to the target by themselves, by name.
    pub guns: BTreeMap<String, GunDefinition>,
    /// Parts of its body that open to let something in or out, by name.
    pub openings: BTreeMap<String, OpeningDefinition>,
    /// What it shoots, by the name the actions give it.
    pub projectiles: BTreeMap<String, ProjectileBinding>,
    /// Those that its scripts launch, by the name the actions give them.
    pub launches: BTreeMap<String, LaunchBinding>,
    /// What it shows when its scripts ask for it, by the names of the effects.
    pub sights: BTreeMap<DefinitionId, SightBinding>,
    /// Whether the machine never aims at it.
    pub escapes_minds: bool,
    /// Borgs of the disc it turns into, by the role that does it.
    pub forms: BTreeMap<String, BorgKind>,
    /// What appears on what guards it when this is struck, or nothing for the usual effect of the rules.
    pub guard_effect: Option<DefinitionId>,
    /// What appears when it explodes, or nothing for the usual effect of the rules.
    pub explosion_effect: Option<DefinitionId>,
    /// How it becomes one with the partners the disc gives it.
    pub fusion: FusionBinding,
    /// What the roles begin with whose sequences show it in its second place, where the camera stays elsewhere.
    pub second_views: Vec<String>,
    /// Values only its actions read.
    pub extra: toml::Table,
}

impl OwnBorgBindings {
    /// Reads a folder with a file for each borg, named after it.
    ///
    /// A file with a `based_on` field completes the one of the borg it names, or one of the shared folder inside.
    ///
    /// # Errors
    /// Fails when a file is unreadable, not valid, not named after a borg, or based on something without file.
    pub fn read_folder(folder: &Path) -> Result<BTreeMap<BorgKind, Self>, ImportError> {
        let mut kinds = Vec::new();
        let mut definitions = BTreeMap::new();
        for path in tables_of(folder)? {
            let kind = BorgKind::try_from(name_of(&path)).map_err(|source| ImportError::InvalidFileName {
                path: path.clone(),
                source,
            })?;
            definitions.insert(key_of(&kind.to_string())?, read_table(path)?);
            kinds.push(kind);
        }
        let shared = folder.join(SHARED_FOLDER);
        if shared.is_dir() {
            for path in tables_of(&shared)? {
                definitions.insert(key_of(&name_of(&path))?, read_table(path)?);
            }
        }
        let layer = Layer {
            name: LAYER_NAME.to_owned(),
            definitions,
        };
        let mut files = LayerStack::default();
        files
            .push(layer)
            .map_err(|error| ImportError::Borgs(Box::new(error)))?;
        let borgs = kinds.into_iter().map(|kind| {
            let key = key_of(&kind.to_string())?;
            let borg = typed_table(files.definitions()[&key].table.clone());
            let borg = borg.map_err(|error| ImportError::InvalidBorg {
                borg: key.id,
                source: Box::new(error.into()),
            })?;
            Ok((kind, borg))
        });
        borgs.collect()
    }
}

/// The files of a folder that tell about borgs.
fn tables_of(folder: &Path) -> Result<Vec<PathBuf>, ImportError> {
    let unreadable = |source| ImportError::Unreadable {
        path: folder.to_owned(),
        source,
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.extension() == Some(OsStr::new(BINDINGS_EXTENSION)) {
            paths.push(path);
        }
    }
    Ok(paths)
}

fn name_of(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn read_table(path: PathBuf) -> Result<toml::Table, ImportError> {
    let text = fs::read_to_string(&path).map_err(|source| ImportError::Unreadable {
        path: path.clone(),
        source,
    })?;
    toml::from_str(&text).map_err(|source| ImportError::InvalidFile {
        path,
        source: Box::new(source),
    })
}

/// Name of a file among the others.
fn key_of(name: &str) -> Result<DefinitionKey, ImportError> {
    Ok(DefinitionKey {
        kind: DefinitionKind::Borg,
        id: name.to_owned().try_into()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_tells_about_the_borg_it_is_named_after() {
        let folder = std::env::temp_dir().join(format!("capsule_own_borgs_{}", std::process::id()));
        fs::create_dir_all(folder.join(SHARED_FOLDER)).unwrap();
        fs::write(
            folder.join(SHARED_FOLDER).join("robot_shots.toml"),
            "[attacks]\nshot = \"shot_0\"\n",
        )
        .unwrap();
        fs::write(
            folder.join("pl0606.toml"),
            "based_on = \"robot_shots\"\n[parts]\nblade = { layout = \"held\", record = 2 }\n",
        )
        .unwrap();
        fs::write(
            folder.join("pl061b.toml"),
            "based_on = \"pl0606\"\nparts.blade.record = 3\n[forms]\nspecial = \"pl0606\"\n",
        )
        .unwrap();
        fs::write(folder.join("notes.md"), "not a borg").unwrap();
        let borgs = OwnBorgBindings::read_folder(&folder);
        fs::write(folder.join("Bad Name.toml"), "").unwrap();
        let refused = OwnBorgBindings::read_folder(&folder);
        fs::remove_dir_all(&folder).unwrap();

        let borgs = borgs.unwrap();
        let kind = |variant| BorgKind { family: 6, variant };
        let (robot, plane) = (&borgs[&kind(6)], &borgs[&kind(0x1b)]);
        assert_eq!(borgs.len(), 2);
        let blade = |borg: &OwnBorgBindings| borg.parts["blade"].record.record();
        assert_eq!((blade(robot), blade(plane)), (2, 3));
        assert_eq!(robot.attacks["shot"], "shot_0");
        assert_eq!(robot.attacks, plane.attacks);
        assert_eq!(plane.forms["special"], kind(6));
        assert!(matches!(refused, Err(ImportError::InvalidFileName { .. })));
    }
}
