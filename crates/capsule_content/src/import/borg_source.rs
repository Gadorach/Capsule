use super::{BorgKind, ImportError};
use crate::asset::AssetName;
use crate::definition::common::DefinitionId;

/// Where a borg comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BorgSource {
    /// The borg that owns the files.
    pub(super) owner: BorgKind,
    /// The borg the tables are about, another one when it is what the owner turns into.
    pub(super) kind: BorgKind,
}

impl BorgSource {
    /// The file of the borg.
    pub(super) fn file(self) -> Result<AssetName, ImportError> {
        Ok(format!("{}.pzz", self.owner).try_into()?)
    }

    /// Name of the definition of the borg.
    pub(super) fn id(self) -> Result<DefinitionId, ImportError> {
        let Self { owner, kind } = self;
        let id = if owner == kind {
            owner.to_string()
        } else {
            format!("{owner}_as_{kind}")
        };
        Ok(id.try_into()?)
    }

    /// The borg this one is a form of, or nothing when it is a borg of its own.
    pub(super) fn form_of(self) -> Result<Option<DefinitionId>, ImportError> {
        let is_form = self.owner != self.kind;
        Ok(is_form.then(|| self.owner.to_string().try_into()).transpose()?)
    }

    /// A borg with its own files.
    pub(super) const fn own(kind: BorgKind) -> Self {
        Self { owner: kind, kind }
    }

    /// The same files with the tables of another borg.
    pub(super) const fn turned_into(self, kind: BorgKind) -> Self {
        Self {
            owner: self.owner,
            kind,
        }
    }
}
