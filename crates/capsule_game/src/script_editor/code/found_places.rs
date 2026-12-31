use std::ops::Range;

use capsule_script::editing::Search;
use egui::Id;

use crate::script_editor::document::ScriptDocument;

/// Where what is looked for is in a script, looked for again when either changes.
#[derive(Debug, Clone, Default)]
pub(super) struct FoundPlaces {
    /// The places.
    pub(super) places: Vec<Range<usize>>,
    search: Search,
    text: Option<(Id, u64)>,
}

impl FoundPlaces {
    /// Looks for something in a script, and tells whether it is not what was looked for before.
    pub(super) fn follow(&mut self, document: &ScriptDocument, search: &Search) -> bool {
        let text = Some((document.id, document.revision));
        let is_other = self.search != *search;
        if is_other || self.text != text {
            self.places = search.places(&document.text);
            self.search.clone_from(search);
            self.text = text;
        }
        is_other
    }
}
