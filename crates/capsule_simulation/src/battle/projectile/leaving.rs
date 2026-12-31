use capsule_script::convert::{number, whole_number};
use glam::{Affine3A, Vec3};
use rhai::{Array, Dynamic, ImmutableString, Map};

use super::Projectile;

/// Fields of what a script asks for.
const NAME: &str = "name";
const POSITION: &str = "position";
const DIRECTION: &str = "direction";
const SIZE: &str = "size";
const HEIGHT: &str = "height";
const JOINT: &str = "joint";
const EXTRA: &str = "extra";
const EXPECTED: &str = "a list of names, or of tables with a name, a position, a direction, a height, a size, a joint and other values";

/// Something a projectile leaves behind.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Leaving {
    /// Name of the projectile in the borg.
    pub(in crate::battle) name: ImmutableString,
    /// Where it appears.
    pub(in crate::battle) place: Affine3A,
    /// Joint of the unit it stays on instead of its own, if any.
    pub(in crate::battle) joint: Option<usize>,
    /// What its size is multiplied by.
    pub(in crate::battle) size: f32,
    /// Values only its behaviour reads, over those of its definition.
    pub(in crate::battle) extra: Map,
}

impl Leaving {
    /// Something of the size of a projectile that appears somewhere, along its direction.
    pub(super) fn at(projectile: &Projectile, position: Vec3, name: ImmutableString) -> Self {
        Self {
            name,
            place: projectile.frame(position, projectile.direction, Vec3::Y),
            joint: None,
            size: projectile.size(),
            extra: Map::new(),
        }
    }

    /// Everything a script asks a projectile to leave behind.
    pub(super) fn asked(projectile: &Projectile, value: Dynamic) -> Result<Vec<Self>, &'static str> {
        let asked: Array = value.into_typed_array().map_err(|_| EXPECTED)?;
        asked
            .into_iter()
            .map(|asked| Self::one(projectile, asked).ok_or(EXPECTED))
            .collect()
    }

    fn one(projectile: &Projectile, asked: Dynamic) -> Option<Self> {
        if asked.is_string() {
            return Some(Self::at(
                projectile,
                projectile.position,
                asked.into_immutable_string().ok()?,
            ));
        }
        let asked: Map = asked.try_cast()?;
        let name = asked.get(NAME)?.clone().into_immutable_string().ok()?;
        let vector = |field, usual| match asked.get(field) {
            Some(value) => value.clone().try_cast(),
            None => Some(usual),
        };
        let direction: Vec3 = vector(DIRECTION, projectile.direction)?;
        let position = vector(POSITION, projectile.position)?;
        let height = vector(HEIGHT, Vec3::Y)?;
        Some(Self {
            name,
            place: projectile.frame(
                position,
                direction.normalize_or(projectile.direction),
                height.normalize_or(Vec3::Y),
            ),
            joint: match asked.get(JOINT) {
                Some(joint) => Some(usize::try_from(whole_number(joint).ok()?).ok()?),
                None => None,
            },
            size: match asked.get(SIZE) {
                Some(size) => number(size).ok()?,
                None => projectile.size(),
            },
            extra: match asked.get(EXTRA) {
                Some(extra) => extra.clone().try_cast()?,
                None => Map::new(),
            },
        })
    }
}
