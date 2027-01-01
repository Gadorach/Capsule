use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::PORT_COUNT;
use crate::board::Shared;

/// The names of those who hold the controllers, when they play on their own computers, every copy being the same names.
#[derive(Debug, Clone, Default)]
pub struct PortNames(Shared<[String; PORT_COUNT]>);

impl PortNames {
    /// The names at a screen boundary, unaffected by later arrivals.
    #[must_use]
    pub fn apart(&self) -> Self {
        Self(Shared::new(self.0.lock().clone()))
    }

    /// The name of a player, which is empty when nobody has told it.
    #[must_use]
    pub fn name(&self, port: usize) -> String {
        self.0.lock().get(port).cloned().unwrap_or_default()
    }

    /// Tells the name of a player.
    pub fn give(&self, port: usize, name: String) {
        if let Some(known) = self.0.lock().get_mut(port) {
            *known = name;
        }
    }
}

impl Serialize for PortNames {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.lock().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PortNames {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Deserialize::deserialize(deserializer).map(|names| Self(Shared::new(names)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_learns_the_names() {
        let names = PortNames::default();
        let copy = names.clone();
        copy.give(1, "Mana".to_owned());
        copy.give(PORT_COUNT, "Sho".to_owned());
        assert_eq!(names.name(1), "Mana");
        assert!(names.name(0).is_empty() && names.name(PORT_COUNT).is_empty());
    }
}
