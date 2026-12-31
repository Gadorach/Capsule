use capsule_disc::executable::DolExecutable;
use toml::{Table, Value};

use super::LayoutError;
use super::carried::Carried;
use crate::import::jet::JetReader;
use crate::import::trail::TrailReader;
use crate::import::{BorgBindings, RegionProfile};

/// Fields of a projectile.
const JET: &str = "jet";
const TRAILS: &str = "trails";

/// Reads what projectiles and parts carry.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct CarriedReader<'a> {
    jets: JetReader<'a>,
    trails: TrailReader<'a>,
}

impl<'a> CarriedReader<'a> {
    pub(in crate::import) const fn new(
        executable: &'a DolExecutable,
        profile: &'a RegionProfile,
        bindings: &'a BorgBindings,
    ) -> Self {
        Self {
            jets: JetReader {
                executable,
                tables: &profile.jets,
                bindings: &bindings.jets,
            },
            trails: TrailReader {
                executable,
                tables: &profile.trails,
                bindings: &bindings.trails,
            },
        }
    }

    /// The fields of what is carried by something of a layout.
    pub(super) fn read(&self, layout: &str, carried: &Carried) -> Result<Table, LayoutError> {
        let unread = |source| LayoutError::Record {
            layout: layout.to_owned(),
            source,
        };
        let unwritten = |source| LayoutError::Carried {
            layout: layout.to_owned(),
            source,
        };
        let mut fields = Table::new();
        if let Some(record) = carried.jet {
            let jet = self.jets.jet(record).map_err(unread)?;
            fields.insert(JET.to_owned(), Value::try_from(jet).map_err(unwritten)?);
        }
        if !carried.trails.is_empty() {
            let trails = carried.trails.iter().map(|&record| self.trails.trail(record));
            let trails: Vec<_> = trails.collect::<Result<_, _>>().map_err(unread)?;
            fields.insert(TRAILS.to_owned(), Value::try_from(trails).map_err(unwritten)?);
        }
        Ok(fields)
    }
}
