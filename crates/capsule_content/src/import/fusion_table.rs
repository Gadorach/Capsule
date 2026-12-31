use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::borg_source::BorgSource;
use super::{BorgKind, FusionBinding, ImportError};
use crate::definition::borg::{FusionDefinition, FusionResult};

const ENTRY_SIZE: u32 = 4;
const ENTRY_RESULT: u32 = 2;
/// Partner that ends a list.
const END: u16 = 0xffff;

/// What the borgs of the disc become, by their partners.
pub(super) type FusionList = BTreeMap<BorgKind, BorgKind>;

/// Reads the borgs that become one together.
pub(super) struct FusionTable<'a> {
    pub(super) executable: &'a DolExecutable,
    /// Lists of partners, by family.
    pub(super) table: Address,
}

impl FusionTable<'_> {
    /// What a borg becomes with each of its partners.
    pub(super) fn read(&self, kind: BorgKind) -> Result<FusionList, DolExecutableError> {
        let family = self.executable.table_pointer(self.table, kind.family)?;
        let list = match family {
            Some(family) => self.executable.table_pointer(family, kind.variant)?,
            None => None,
        };
        list.map_or_else(
            || Ok(FusionList::new()),
            |list| read_list(|offset| self.executable.u16(list.offset(offset))),
        )
    }
}

/// The definition of what a borg becomes, if it has any partner.
pub(super) fn fusion_of(
    list: &FusionList,
    binding: FusionBinding,
) -> Result<Option<FusionDefinition>, ImportError> {
    let with = list.iter().map(|(&partner, &into)| {
        let partner = BorgSource::own(partner).id()?;
        let into = BorgSource::own(into);
        let result = FusionResult {
            into: into.id()?,
            rider: into.turned_into(into.kind.next()).id()?,
        };
        Ok((partner, result))
    });
    let with: BTreeMap<_, _> = with.collect::<Result<_, ImportError>>()?;
    Ok((!with.is_empty()).then_some(FusionDefinition {
        leads: binding.leads,
        place: binding.place,
        with,
    }))
}

fn read_list(
    read: impl Fn(u32) -> Result<u16, DolExecutableError>,
) -> Result<FusionList, DolExecutableError> {
    let mut results = BTreeMap::new();
    for entry in (0..).step_by(ENTRY_SIZE as usize) {
        let partner = read(entry)?;
        if partner == END {
            break;
        }
        let result = read(entry + ENTRY_RESULT)?;
        results.insert(BorgKind::from_number(partner), BorgKind::from_number(result));
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borg_becomes_what_its_list_tells_and_its_partner_what_follows() {
        let words = [0x0601, 0x0602, 0x0609, 0x060c, END, 0x0600];
        let list = read_list(|offset| Ok(words[offset as usize / size_of::<u16>()])).expect("a list");
        let fusion = fusion_of(&list, FusionBinding::default()).expect("valid names");
        let fusion = fusion.expect("partners").with.into_iter();
        let results: Vec<_> = fusion
            .map(|(partner, result)| [partner, result.into, result.rider].map(|id| id.to_string()))
            .collect();
        let expected = [
            ["pl0601", "pl0602", "pl0602_as_pl0603"],
            ["pl0609", "pl060c", "pl060c_as_pl060d"],
        ];
        assert_eq!(results, expected.map(|names| names.map(str::to_owned)));
    }

    #[test]
    fn a_borg_without_partner_becomes_nothing() {
        let fusion = fusion_of(&FusionList::new(), FusionBinding::default());
        assert_eq!(fusion.expect("no name"), None);
    }
}
