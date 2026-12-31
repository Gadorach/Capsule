use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use toml::Table;

use super::hand::Hand;
use super::imported_hand::ImportedHand;
use super::layout::{CarriedReader, LayoutError, LayoutReader, LayoutRequest};
use super::part_entry::PartEntry;
use super::{BorgBindings, ImportError, PartBinding, RegionProfile};
use crate::definition::borg::part::{PartBearer, PartDefinition};
use crate::definition::common::DefinitionId;

const ENTRY_SIZE: u32 = 4;
const ENTRY_JOINT: u32 = 1;
const ENTRY_HOLDER: u32 = 2;
const LAST_ENTRY: u8 = 0xff;

const HELD_BY_LEFT_HAND: u8 = 0;
const HELD_BY_RIGHT_HAND: u8 = 1;
const HELD_BY_JOINT: std::ops::RangeInclusive<u8> = 2..=6;

const BODY_LEFT_HAND: u32 = 0xbe;
const BODY_RIGHT_HAND: u32 = 0xbf;

/// Field of the definition of a part that is missing when it has no model.
const PART_FIELD: &str = "part";

/// A part of a borg, by name.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ImportedPart {
    pub(super) name: String,
    pub(super) definition: PartDefinition,
    /// The hand it is, if it is one.
    pub(super) hand: Option<ImportedHand>,
}

/// Reads the parts a borg shows.
pub(super) struct PartReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) profile: &'a RegionProfile,
    pub(super) bindings: &'a BorgBindings,
    pub(super) borg: &'a DefinitionId,
    /// Position of the borg in its family.
    pub(super) variant: u32,
}

impl PartReader<'_> {
    /// The parts of the list of the disc, except those the borg names again, then the ones it names.
    pub(super) fn read(
        &self,
        own: &BTreeMap<String, PartBinding>,
        family: u32,
        body: Address,
    ) -> Result<Vec<ImportedPart>, ImportError> {
        let mut parts = self.body_parts(family, body)?;
        for (name, binding) in own {
            let part = self
                .own_part(name, binding)
                .map_err(|source| ImportError::Layout {
                    borg: self.borg.clone(),
                    source: Box::new(source),
                })?;
            parts.retain(|part| part.name != *name);
            parts.extend(part);
        }
        Ok(parts)
    }

    fn body_parts(&self, family: u32, body: Address) -> Result<Vec<ImportedPart>, DolExecutableError> {
        let executable = self.executable;
        let list = match executable.table_pointer(self.profile.tables.part_lists, family)? {
            Some(variants) => executable.table_pointer(variants, self.variant)?,
            None => None,
        };
        let Some(list) = list else {
            return Ok(Vec::new());
        };
        let entries = self.part_entries(list)?;
        let hands_at = |joint: usize| {
            entries
                .iter()
                .filter(|entry| usize::from(entry.joint) == joint)
                .count()
        };
        let first_left_hand = usize::from(executable.u8(body.offset(BODY_LEFT_HAND))?);
        let first_right_hand = usize::from(executable.u8(body.offset(BODY_RIGHT_HAND))?);
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut parts = Vec::new();
        for entry in &entries {
            let part = usize::from(entry.part);
            let (name, side, first, joint) = match entry.holder {
                HELD_BY_LEFT_HAND => {
                    let joint = self.bindings.left_hand_joint;
                    ("left_hand", Some(Hand::Left), first_left_hand, joint)
                }
                HELD_BY_RIGHT_HAND => {
                    let joint = self.bindings.right_hand_joint;
                    ("right_hand", Some(Hand::Right), first_right_hand, joint)
                }
                holder if HELD_BY_JOINT.contains(&holder) => ("part", None, 0, entry.joint.into()),
                _ => continue,
            };
            let hand = side.map(|side| ImportedHand {
                side,
                position: part,
                count: hands_at(joint),
            });
            let count = counts.entry(name).or_default();
            *count += 1;
            parts.push(ImportedPart {
                name: numbered(name, *count),
                definition: PartDefinition {
                    is_hidden: false,
                    part: first + part,
                    joint,
                    joint_rotation: [0.0; 3],
                    translation: [0.0; 3],
                    rotation: [0.0; 3],
                    is_upright: false,
                    faces_camera: false,
                    bearer: if hand.is_some() {
                        PartBearer::Both
                    } else {
                        PartBearer::Unit
                    },
                    opacities: BTreeMap::new(),
                    is_followed: false,
                    drawn: None,
                    places: BTreeMap::new(),
                    follows: None,
                    dangles: None,
                    streams: None,
                    guard: None,
                    extra: Table::new(),
                },
                hand,
            });
        }
        Ok(parts)
    }

    /// The entries of a list of parts.
    fn part_entries(&self, list: Address) -> Result<Vec<PartEntry>, DolExecutableError> {
        let mut entries = Vec::new();
        let mut address = list;
        loop {
            let part = self.executable.u8(address)?;
            if part == LAST_ENTRY {
                return Ok(entries);
            }
            entries.push(PartEntry {
                part,
                joint: self.executable.u8(address.offset(ENTRY_JOINT))?,
                holder: self.executable.u8(address.offset(ENTRY_HOLDER))?,
            });
            address = address.offset(ENTRY_SIZE);
        }
    }

    /// A part whose layout is in the content, or nothing when the disc gives it no part of the model.
    fn own_part(&self, name: &str, binding: &PartBinding) -> Result<Option<ImportedPart>, LayoutError> {
        let reader = LayoutReader {
            executable: self.executable,
            tables: &self.profile.layout_tables,
            layouts: &self.bindings.part_layouts,
            scene: &self.bindings.objects.scene,
            carried: CarriedReader::new(self.executable, self.profile, self.bindings),
            variant: self.variant,
        };
        let request = LayoutRequest {
            layout: &binding.layout,
            table: binding.table.as_deref(),
            record: binding.record,
            changes: &binding.changes,
        };
        let (definition, _) = reader.read_table(request)?;
        if !definition.contains_key(PART_FIELD) {
            return Ok(None);
        }
        Ok(Some(ImportedPart {
            name: name.to_owned(),
            definition: LayoutReader::define(request.layout, definition)?,
            hand: None,
        }))
    }
}

/// The name alone for the first part, then the name and its number.
fn numbered(name: &str, number: usize) -> String {
    if number == 1 {
        name.to_owned()
    } else {
        format!("{name}_{number}")
    }
}
