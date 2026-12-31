use std::sync::Arc;
use std::time::Instant;

use capsule_content::definition::form::{FormNames, FormPreview};
use capsule_content::library::ContentLibrary;

use super::{ContentPreview, HeardItem, PreviewSubject};
use crate::content_editor::ContentEditorView;

/// Plays what the player wants to hear, without showing anything.
#[derive(Debug, Default)]
pub struct HeardPreview {
    preview: ContentPreview,
    heard: Option<HeardItem>,
}

impl HeardPreview {
    /// What is heard, or is about to be.
    pub const fn heard(&self) -> Option<&HeardItem> {
        self.heard.as_ref()
    }

    /// Whether something is being prepared.
    pub const fn is_busy(&self) -> bool {
        self.preview.is_busy()
    }

    /// Plays something from its beginning, or stops it when it is what is heard.
    pub fn toggle(&mut self, item: HeardItem) {
        let is_heard = self.heard.as_ref() == Some(&item);
        self.stop();
        self.heard = (!is_heard).then_some(item);
    }

    /// Plays nothing any more.
    pub fn stop(&mut self) {
        self.preview.clear();
        self.heard = None;
    }

    /// Goes on until a moment.
    pub fn advance(&mut self, now: Instant) {
        self.preview.advance(now);
        if self.preview.is_over() {
            self.stop();
        }
    }

    /// Prepares what is heard, `library` being the game with the definitions as they are.
    pub fn follow(&mut self, view: &ContentEditorView, library: Option<&Arc<ContentLibrary>>) {
        let Some((item, library)) = self.heard.as_ref().zip(library) else {
            return;
        };
        let mut forms = view.library.forms.values();
        let form = forms.find(|form| form.kind == Some(item.key.kind));
        let Some(FormPreview {
            screen, arguments, ..
        }) = form.and_then(|form| form.preview.as_ref())
        else {
            return;
        };
        let names = FormNames {
            entry: &item.entry,
            ..FormNames::of(&item.key.id)
        };
        let subject = PreviewSubject {
            library: Arc::clone(library),
            screen: screen.clone(),
            arguments: names.table(arguments),
        };
        self.preview.hear(view.levels);
        self.preview.follow(subject, view);
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::DefinitionKey;

    use super::*;

    #[test]
    fn the_same_button_plays_and_stops() {
        let item = |id: &str| {
            HeardItem::whole(DefinitionKey {
                kind: DefinitionKind::Music,
                id: id.parse().expect("a name"),
            })
        };
        let mut preview = HeardPreview::default();
        preview.toggle(item("first"));
        assert_eq!(preview.heard(), Some(&item("first")));
        preview.toggle(item("second"));
        assert_eq!(preview.heard(), Some(&item("second")));
        preview.toggle(item("second"));
        assert_eq!(preview.heard(), None);
    }
}
