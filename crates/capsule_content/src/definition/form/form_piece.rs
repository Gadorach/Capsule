use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::FormOwner;
use crate::asset::AssetReference;
use crate::place::FieldPlace;

/// The piece of a model on which the numbers of a field are seen, each of them having its moment in the first movement of the piece.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormPiece {
    /// The text of the editor that tells which one it is.
    pub name: String,
    /// The definition that has the places below.
    pub of: FormOwner,
    /// Where it names the model.
    pub model: FieldPlace,
    /// Where it has a table for each piece.
    pub pieces: FieldPlace,
    /// Where such a table has the position of the piece in the model.
    pub piece: FieldPlace,
    /// The field beside the one that is shown that has the position of the table.
    pub item: String,
    /// Where the definition has the moment of each number, in frames.
    pub moments: FieldPlace,
    /// Number of frames that the piece goes through from each moment, when it comes and goes.
    #[serde(default)]
    pub span: f32,
}

/// A piece of a model, with the moments of its first movement at which it is looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenPiece {
    /// The text of the editor that tells which one it is.
    pub name: String,
    /// The model.
    pub model: AssetReference,
    /// The position of the piece in the model.
    pub piece: usize,
    /// The moments, in frames.
    pub moments: Vec<f32>,
    /// Number of frames that the piece goes through from each of them.
    pub span: f32,
}

impl FormPiece {
    /// The piece that a definition has at a position of its list, if everything is there.
    #[must_use]
    pub fn seen(&self, owner: &Table, item: usize) -> Option<SeenPiece> {
        let model = self.model.read(owner)?.clone().try_into().ok()?;
        let pieces = self.pieces.read(owner)?.as_array()?;
        let piece = self.piece.read(pieces.get(item)?.as_table()?)?.as_integer()?;
        let moments = self.moments.read(owner)?.as_array()?.iter();
        Some(SeenPiece {
            name: self.name.clone(),
            model,
            piece: piece.try_into().ok()?,
            moments: moments.map(number).collect::<Option<_>>()?,
            span: self.span,
        })
    }
}

fn number(value: &Value) -> Option<f32> {
    let whole = || value.as_integer().map(|number| number as f64);
    value.as_float().or_else(whole).map(|number| number as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("a table")
    }

    fn form() -> FormPiece {
        let text = "name = 'ground'\nof = { kind = 'screens', id = 'map' }\nmodel = 'scenes.land'\npieces = 'places'\npiece = 'piece'\n\
                    item = 'place'\nmoments = 'looks'\nspan = 1.0";
        toml::from_str(text).expect("a piece")
    }

    #[test]
    fn a_piece_is_the_one_of_the_item() {
        let owner = table(
            "looks = [0, 2.5]\nplaces = [{ piece = 2 }, { piece = 7 }]\n\
             scenes = { land = { file = 'land.arc' } }",
        );
        let seen = form().seen(&owner, 1).expect("the second piece");
        assert_eq!(
            (seen.piece, seen.span, &seen.moments[..]),
            (7, 1.0, &[0.0, 2.5][..])
        );
        assert_eq!(seen.model.file.as_str(), "land.arc");
        assert_eq!(form().seen(&owner, 2), None);
    }

    #[test]
    fn nothing_is_seen_where_something_is_missing() {
        let owner = table("looks = [0]\nplaces = [{ piece = 2 }]");
        assert_eq!(form().seen(&owner, 0), None);
        let owner =
            table("looks = [0]\nplaces = [{ piece = -1 }]\nscenes = { land = { file = 'land.arc' } }");
        assert_eq!(form().seen(&owner, 0), None);
    }
}
