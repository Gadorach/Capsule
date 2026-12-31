use std::collections::BTreeMap;

use capsule_content::asset::AssetName;
use capsule_content::definition::audio::{SoundName, SoundtrackDefinition};
use capsule_content::definition::common::ListPosition;
use capsule_content::definition::{DefinitionKind, PieceRetouch, RepaintDefinition, RetouchDefinition};

/// A definition that the editor changes one entry at a time.
pub trait ListedDefinition {
    /// Its family.
    const KIND: DefinitionKind;
    /// What names an entry.
    type Key: Ord;
    /// What an entry tells.
    type Entry;

    /// Its entries.
    fn entries(&mut self) -> &mut BTreeMap<Self::Key, Self::Entry>;
}

impl ListedDefinition for RetouchDefinition {
    const KIND: DefinitionKind = DefinitionKind::Retouch;
    type Key = ListPosition;
    type Entry = PieceRetouch;

    fn entries(&mut self) -> &mut BTreeMap<ListPosition, PieceRetouch> {
        &mut self.pieces
    }
}

impl ListedDefinition for RepaintDefinition {
    const KIND: DefinitionKind = DefinitionKind::Repaint;
    type Key = ListPosition;
    type Entry = AssetName;

    fn entries(&mut self) -> &mut BTreeMap<ListPosition, AssetName> {
        &mut self.pictures
    }
}

impl ListedDefinition for SoundtrackDefinition {
    const KIND: DefinitionKind = DefinitionKind::Soundtrack;
    type Key = String;
    type Entry = SoundName;

    fn entries(&mut self) -> &mut BTreeMap<String, SoundName> {
        &mut self.musics
    }
}
