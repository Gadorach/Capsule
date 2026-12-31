use thiserror::Error;
use toml::Table;

use crate::definition::borg::combat::ProjectileDefinition;
use crate::layer::{merge, typed_table};

/// Why a borg cannot change the projectile a table gives it.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ProjectileChangeError {
    /// The projectile cannot be written as a table.
    #[error("cannot write the projectile of the table")]
    Write(#[from] toml::ser::Error),
    /// The changes do not give a projectile.
    #[error("the changes do not give a projectile")]
    Read(#[from] toml::de::Error),
}

/// A projectile with what a borg changes in it.
pub(super) fn changed(
    projectile: ProjectileDefinition,
    changes: &Table,
) -> Result<ProjectileDefinition, ProjectileChangeError> {
    if changes.is_empty() {
        return Ok(projectile);
    }
    let mut definition = Table::try_from(projectile)?;
    merge(&mut definition, changes.clone());
    typed_table(definition).map_err(|error| toml::de::Error::from(error).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn projectile() -> ProjectileDefinition {
        ProjectileDefinition::straight(40.0, 30, "swing_1".to_owned())
    }

    #[test]
    fn a_borg_changes_what_it_names_only() {
        let changes = toml::from_str("joint = 2\noffset = [1.0, 2.0, 3.0]").expect("a valid table");
        let changed = changed(projectile(), &changes).expect("a valid projectile");
        let expected = ProjectileDefinition {
            joint: Some(2),
            offset: [1.0, 2.0, 3.0],
            ..projectile()
        };
        assert_eq!(changed, expected);
    }

    #[test]
    fn a_change_that_means_nothing_is_an_error() {
        let changes = toml::from_str("colour = 2").expect("a valid table");
        assert!(changed(projectile(), &changes).is_err());
    }
}
