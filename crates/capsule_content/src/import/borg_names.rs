use std::collections::BTreeMap;

use super::borg_source::BorgSource;
use super::{BorgKind, ImportError};
use crate::definition::common::DefinitionId;

/// Names of the definitions of the borgs, by the numbers the disc gives them.
#[derive(Debug, Default)]
pub(super) struct BorgNames(BTreeMap<BorgKind, DefinitionId>);

impl BorgNames {
    /// Notes the definition of a borg, unless another one is already about it.
    pub(super) fn add(&mut self, source: BorgSource) -> Result<(), ImportError> {
        let id = source.id()?;
        self.0.entry(source.kind).or_insert(id);
        Ok(())
    }

    /// Name of the definition of a borg, which is a form of another one when it has no files of its own.
    pub(super) fn of(&self, number: u16) -> Result<DefinitionId, ImportError> {
        let kind = BorgKind::from_number(number);
        let known = self.0.get(&kind).cloned();
        Ok(known.map_or_else(|| kind.to_string().try_into(), Ok)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borg_without_files_has_the_name_of_a_form() {
        let owner = BorgSource::own(BorgKind::from_number(0x0604));
        let form = owner.turned_into(BorgKind::from_number(0x0605));
        let mut names = BorgNames::default();
        for source in [owner, form, form.turned_into(owner.kind)] {
            names.add(source).expect("a valid name");
        }

        let name = |number| names.of(number).expect("a valid name").to_string();
        assert_eq!(name(0x0604), "pl0604");
        assert_eq!(name(0x0605), "pl0604_as_pl0605");
        assert_eq!(name(0x0905), "pl0905");
    }
}
