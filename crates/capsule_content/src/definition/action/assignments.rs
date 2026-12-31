use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Values given to the fields of a unit, in the order they are written.
///
/// Each value is the text of an expression.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Assignments(pub Vec<(String, String)>);

impl Assignments {
    /// Whether nothing is assigned.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Assignments {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (field, expression) in &self.0 {
            map.serialize_entry(field, expression)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Assignments {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(AssignmentsVisitor)
    }
}

struct AssignmentsVisitor;

impl<'de> Visitor<'de> for AssignmentsVisitor {
    type Value = Assignments;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a table of expressions")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut assignments = Vec::new();
        while let Some(assignment) = map.next_entry()? {
            assignments.push(assignment);
        }
        Ok(Assignments(assignments))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_order_is_kept() {
        let table: toml::Table = toml::from_str("zebra = '1'\nant = '2'\nmole = '3'").expect("valid table");
        let assignments: Assignments = table.try_into().expect("valid assignments");
        let fields: Vec<_> = assignments.0.iter().map(|(field, _)| field.as_str()).collect();
        assert_eq!(fields, ["zebra", "ant", "mole"]);
    }
}
