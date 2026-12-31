use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use super::carried::Carried;
use super::draft::Draft;
use super::{CarriedReader, LayoutError, OtherProjectile, RecordIndex, RecordLayout, ShotRecord};
use crate::asset::AssetReference;
use crate::layer::{merge, typed_table};

/// Reads the projectiles and the parts of the borgs whose layout is in the content.
pub(in crate::import) struct LayoutReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// Where each table is.
    pub(in crate::import) tables: &'a BTreeMap<String, Address>,
    pub(in crate::import) layouts: &'a BTreeMap<String, RecordLayout>,
    /// Scene with the pieces every borg can shoot.
    pub(in crate::import) scene: &'a AssetReference,
    /// Reads what some of them carry.
    pub(in crate::import) carried: CarriedReader<'a>,
    /// Position of the borg in its family.
    pub(in crate::import) variant: u32,
}

/// What to read.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct LayoutRequest<'a> {
    /// Its layout.
    pub(in crate::import) layout: &'a str,
    /// The table of the layout that has no name, if there is one.
    pub(in crate::import) table: Option<&'a str>,
    /// Its records.
    pub(in crate::import) record: ShotRecord,
    /// What the borg changes in it.
    pub(in crate::import) changes: &'a Table,
}

impl LayoutReader<'_> {
    /// Reads a definition, and tells which projectiles it refers to.
    pub(in crate::import) fn read<Definition: DeserializeOwned>(
        &self,
        request: LayoutRequest,
    ) -> Result<(Definition, Vec<OtherProjectile>), LayoutError> {
        let (definition, others) = self.read_table(request)?;
        Ok((Self::define(request.layout, definition)?, others))
    }

    /// The definition that what has been read with a layout stands for.
    pub(in crate::import) fn define<Definition: DeserializeOwned>(
        layout: &str,
        definition: Table,
    ) -> Result<Definition, LayoutError> {
        typed_table(definition).map_err(|error| LayoutError::Definition {
            layout: layout.to_owned(),
            source: Box::new(error.into()),
        })
    }

    /// Reads a definition as it is written, and tells which projectiles it refers to.
    pub(in crate::import) fn read_table(
        &self,
        request: LayoutRequest,
    ) -> Result<(Table, Vec<OtherProjectile>), LayoutError> {
        let name = || request.layout.to_owned();
        let layouts = self.completed(request.layout)?;
        let scene = Value::try_from(self.scene).map_err(|source| LayoutError::Scene {
            layout: name(),
            source,
        })?;
        let mut constants = Table::new();
        let mut carried = Carried::default();
        for layout in &layouts {
            merge(&mut constants, layout.constants_of(request.record));
            carried = carried.completed_by(layout.carried());
        }
        let mut draft = Draft::new(constants, &scene, carried);
        for table in layouts.iter().flat_map(|layout| &layout.tables) {
            let table_name = table.table.as_deref().or(request.table);
            let table_name = table_name.ok_or_else(|| LayoutError::UnnamedTable { layout: name() })?;
            let address = self.tables.get(table_name);
            let address = *address.ok_or_else(|| LayoutError::MissingTable {
                layout: name(),
                table: table_name.to_owned(),
            })?;
            let record = match table.index {
                RecordIndex::Record => request.record.record(),
                RecordIndex::Place => request.record.place(),
                RecordIndex::Variant => self.variant,
            };
            for field in &table.fields {
                let address = address.offset(record * table.size + field.at);
                let value = field.kind.read_all(self.executable, address, field.count);
                let value = value.map_err(|source| LayoutError::Record {
                    layout: name(),
                    source,
                })?;
                draft.write(field, value);
            }
        }
        let carried = self.carried.read(request.layout, draft.carried())?;
        draft.carry(carried);
        let others = layouts.iter().flat_map(|layout| layout.others_of(request.record));
        for (path, other) in others {
            draft.refer(path, other.of(request.record.record()));
        }
        let (mut definition, others) = draft.finish();
        merge(&mut definition, request.changes.clone());
        Ok((definition, others))
    }

    /// A layout after the ones it completes, the first one completing nothing.
    fn completed(&self, name: &str) -> Result<Vec<&RecordLayout>, LayoutError> {
        let mut layouts = Vec::new();
        let mut next = Some(name);
        while let Some(name) = next {
            let layout = self.layouts.get(name);
            let layout = layout.ok_or_else(|| LayoutError::UnknownLayout {
                layout: name.to_owned(),
            })?;
            if layouts.len() == self.layouts.len() {
                return Err(LayoutError::CircularLayout {
                    layout: name.to_owned(),
                });
            }
            layouts.push(layout);
            next = layout.like.as_deref();
        }
        layouts.reverse();
        Ok(layouts)
    }
}
