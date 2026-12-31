use capsule_content::place::{FieldPlace, FieldStep};

/// The part of a definition that the player looks at, from one of its items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PreviewFocus {
    part: String,
    item: usize,
}

impl PreviewFocus {
    /// Looks at a part from its first item.
    pub fn choose(&mut self, part: &str) {
        *self = Self {
            part: part.to_owned(),
            item: 0,
        };
    }

    /// Looks at the part where a place is, from the item where it is, unless it is in none of the parts.
    pub fn follow(&mut self, place: &FieldPlace, parts: &[String]) {
        let Some(part) = place
            .first_field()
            .filter(|field| parts.iter().any(|part| part == field))
        else {
            return;
        };
        let item = place.0.iter().find_map(|step| match step {
            FieldStep::Field(_) => None,
            FieldStep::Item(position) => Some(*position),
        });
        *self = Self {
            part: part.to_owned(),
            item: item.unwrap_or_default(),
        };
    }

    /// The part among those there are, the first one when the player has chosen none of them.
    pub fn part<'a>(&self, parts: &'a [String]) -> &'a str {
        let chosen = parts.iter().find(|part| **part == self.part);
        chosen.or_else(|| parts.first()).map_or("", String::as_str)
    }

    /// The item of this part.
    pub fn item(&self, parts: &[String]) -> usize {
        if parts.contains(&self.part) { self.item } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changes_is_looked_at_when_it_is_in_a_part() {
        let parts = ["before".to_owned(), "after".to_owned()];
        let mut focus = PreviewFocus::default();
        assert_eq!((focus.part(&parts), focus.item(&parts)), ("before", 0));
        focus.follow(&"after[3].text".parse().expect("a place"), &parts);
        assert_eq!((focus.part(&parts), focus.item(&parts)), ("after", 3));
        focus.follow(&"title".parse().expect("a place"), &parts);
        assert_eq!((focus.part(&parts), focus.item(&parts)), ("after", 3));
        assert_eq!((focus.part(&parts[..1]), focus.item(&parts[..1])), ("before", 0));
        focus.choose("before");
        assert_eq!((focus.part(&parts), focus.item(&parts)), ("before", 0));
        assert_eq!(focus.part(&[]), "");
    }
}
