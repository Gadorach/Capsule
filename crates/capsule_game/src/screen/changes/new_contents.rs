use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::ScreenContents;

/// What some screens have besides their scripts, instead of what their definitions tell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewContents(BTreeMap<DefinitionId, Arc<ScreenContents>>);

impl NewContents {
    /// What a screen has, if it is not what its definition tells.
    pub fn get(&self, screen: &DefinitionId) -> Option<&Arc<ScreenContents>> {
        self.0.get(screen)
    }

    /// Gives a screen other contents.
    pub fn set(&mut self, screen: DefinitionId, contents: ScreenContents) {
        self.0.insert(screen, Arc::new(contents));
    }

    /// The screens that do not have the same contents in another set, which may be those of their definitions.
    pub fn changes_since<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = &'a DefinitionId> {
        let gone = before.0.keys().filter(|screen| !self.0.contains_key(*screen));
        let changed = self.0.iter();
        let changed = changed.filter(|(screen, contents)| before.0.get(*screen) != Some(*contents));
        gone.chain(changed.map(|(screen, _)| screen))
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::contents::ScreenGoal;

    use super::*;

    #[test]
    fn the_screens_whose_contents_change_are_known() {
        let [title, garage] = ["title", "garage"].map(|name| name.parse::<DefinitionId>().expect("a name"));
        let closing = ScreenContents {
            back: Some(ScreenGoal::Close),
            ..ScreenContents::default()
        };
        let mut before = NewContents::default();
        before.set(title.clone(), closing.clone());
        let mut after = before.clone();
        after.set(title.clone(), closing.clone());
        assert_eq!(after.changes_since(&before).count(), 0);
        after.set(garage.clone(), closing);
        assert_eq!(after.changes_since(&before).collect::<Vec<_>>(), [&garage]);
        assert_eq!(before.changes_since(&after).collect::<Vec<_>>(), [&garage]);
        after.set(title.clone(), ScreenContents::default());
        assert_eq!(after.changes_since(&before).count(), 2);
        assert_eq!(after.get(&title).map(|contents| contents.is_empty()), Some(true));
    }
}
