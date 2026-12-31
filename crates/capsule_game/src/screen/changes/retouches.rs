use capsule_content::asset::AssetReference;
use capsule_content::definition::PieceRetouch;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;

use super::{PieceName, Scope};

/// The pieces that the screens show otherwise than their scripts tell.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Retouches(Vec<Retouch>);

/// A piece, and what changes in the way it is shown.
#[derive(Debug, Clone, PartialEq)]
struct Retouch {
    piece: PieceName,
    /// The screen, or nothing for all those that show the file.
    screen: Option<DefinitionId>,
    change: PieceRetouch,
}

impl Retouches {
    /// Those of the mods.
    pub fn of(library: &ContentLibrary) -> Self {
        let mut retouches = Self::default();
        for definition in library.retouches.values() {
            for (position, change) in &definition.pieces {
                let piece = PieceName::new(&definition.scene, position.0);
                retouches.set(piece, definition.screen.clone(), *change);
            }
        }
        retouches
    }

    /// What changes in a piece of a file on a screen, what is told for this screen coming before the rest.
    pub fn on(&self, screen: &DefinitionId, file: &AssetReference, piece: usize) -> PieceRetouch {
        let known = || self.0.iter().filter(|retouch| retouch.piece.is(file, piece));
        let own = known().find(|retouch| retouch.screen.as_ref() == Some(screen));
        let found = own.or_else(|| known().find(|retouch| retouch.screen.is_none()));
        found.map_or(PieceRetouch::NONE, |retouch| retouch.change)
    }

    /// Changes the way a piece is shown on a screen, or on all of them.
    fn set(&mut self, piece: PieceName, screen: Option<DefinitionId>, change: PieceRetouch) {
        let mut known = self.0.iter_mut();
        let known = known.find(|retouch| retouch.piece == piece && retouch.screen == screen);
        match known {
            Some(retouch) => retouch.change = change,
            None => self.0.push(Retouch {
                piece,
                screen,
                change,
            }),
        }
    }

    /// Changes a piece on a screen, or on all of them.
    ///
    /// What has been told for the screen goes to all of them, or the other way round, when the choice is another one.
    pub fn change(&mut self, piece: &PieceName, screen: &DefinitionId, scope: Scope, change: PieceRetouch) {
        let own = (scope == Scope::Screen).then_some(screen);
        if scope != self.scope(screen, piece) {
            self.remove(piece, if own.is_some() { None } else { Some(screen) });
        }
        let masks_another = own.is_some() && self.is_told(piece, None);
        if change == PieceRetouch::NONE && !masks_another {
            self.remove(piece, own);
        } else {
            self.set(piece.clone(), own.cloned(), change);
        }
    }

    /// Changes on a screen what changes on another one, whose copy it is.
    pub fn copy(&mut self, from: &DefinitionId, to: &DefinitionId) {
        let known = self
            .0
            .iter()
            .filter(|retouch| retouch.screen.as_ref() == Some(from));
        let copies: Vec<_> = known
            .map(|retouch| Retouch {
                screen: Some(to.clone()),
                ..retouch.clone()
            })
            .collect();
        self.0.extend(copies);
    }

    /// Whether what changes in a piece is told for one screen or for all of them.
    pub fn scope(&self, screen: &DefinitionId, piece: &PieceName) -> Scope {
        if !self.is_told(piece, Some(screen)) && self.is_told(piece, None) {
            Scope::EveryScreen
        } else {
            Scope::Screen
        }
    }

    fn is_told(&self, piece: &PieceName, screen: Option<&DefinitionId>) -> bool {
        let mut known = self.0.iter();
        known.any(|retouch| retouch.piece == *piece && retouch.screen.as_ref() == screen)
    }

    /// Shows a piece as the scripts tell again, on a screen or on all of them.
    fn remove(&mut self, piece: &PieceName, screen: Option<&DefinitionId>) {
        self.0
            .retain(|retouch| retouch.piece != *piece || retouch.screen.as_ref() != screen);
    }

    /// The pieces that a screen never draws.
    pub fn hidden_on<'a>(&'a self, screen: &'a DefinitionId) -> impl Iterator<Item = &'a PieceName> {
        let pieces = self.0.iter().map(|retouch| &retouch.piece);
        pieces.filter(|piece| self.on(screen, &piece.file, piece.piece).is_hidden)
    }

    /// What is not as in other retouches: the piece, the screen, and what changes there or nothing when nothing does
    /// any more.
    pub fn changes_since<'a>(
        &'a self,
        before: &'a Self,
    ) -> impl Iterator<Item = (&'a PieceName, Option<&'a DefinitionId>, Option<PieceRetouch>)> {
        let is_known = |retouch: &Retouch| {
            let mut known = self.0.iter();
            known.any(|other| other.piece == retouch.piece && other.screen == retouch.screen)
        };
        let gone = before.0.iter().filter(move |retouch| !is_known(retouch));
        let gone = gone.map(|retouch| (&retouch.piece, retouch.screen.as_ref(), None));
        let changed = self.0.iter().filter(|retouch| !before.0.contains(retouch));
        let changed = changed.map(|retouch| (&retouch.piece, retouch.screen.as_ref(), Some(retouch.change)));
        gone.chain(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_comes_before_all_of_them() {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let [title, garage] = ["title", "garage"].map(|name| name.parse::<DefinitionId>().expect("a name"));
        let piece = PieceName::new(&file, 3);
        let moved = |across| PieceRetouch {
            shift: [across, 0.0, 0.0],
            ..PieceRetouch::NONE
        };
        let mut retouches = Retouches::default();
        assert_eq!(retouches.on(&title, &file, 3), PieceRetouch::NONE);
        retouches.set(piece.clone(), None, moved(1.0));
        retouches.set(piece.clone(), Some(title.clone()), moved(2.0));
        assert_eq!(retouches.on(&title, &file, 3), moved(2.0));
        assert_eq!(retouches.on(&garage, &file, 3), moved(1.0));
        assert_eq!(retouches.on(&garage, &file, 4), PieceRetouch::NONE);
        retouches.set(piece, None, moved(3.0));
        assert_eq!(retouches.on(&garage, &file, 3), moved(3.0));
    }

    #[test]
    fn a_copy_of_a_screen_has_the_changes_of_the_screen() {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let [title, copy, garage] =
            ["title", "copy", "garage"].map(|name| name.parse::<DefinitionId>().expect("a name"));
        let hidden = PieceRetouch {
            is_hidden: true,
            ..PieceRetouch::NONE
        };
        let mut retouches = Retouches::default();
        retouches.set(PieceName::new(&file, 3), Some(title.clone()), hidden);
        retouches.set(PieceName::new(&file, 4), Some(garage), hidden);
        retouches.copy(&title, &copy);
        assert_eq!(retouches.on(&copy, &file, 3), hidden);
        assert_eq!(retouches.on(&title, &file, 3), hidden);
        assert_eq!(retouches.on(&copy, &file, 4), PieceRetouch::NONE);
    }

    #[test]
    fn what_has_changed_since_is_known() {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let title: DefinitionId = "title".parse().expect("a name");
        let [first, second] = [1, 2].map(|piece| PieceName::new(&file, piece));
        let hidden = PieceRetouch {
            is_hidden: true,
            ..PieceRetouch::NONE
        };
        let mut before = Retouches::default();
        before.set(first.clone(), Some(title.clone()), hidden);
        assert_eq!(before.hidden_on(&title).collect::<Vec<_>>(), [&first]);
        let mut after = before.clone();
        assert_eq!(after.changes_since(&before).count(), 0);
        after.change(&first, &title, Scope::Screen, PieceRetouch::NONE);
        after.set(second.clone(), None, hidden);
        let changes: Vec<_> = after.changes_since(&before).collect();
        assert_eq!(
            changes,
            [(&first, Some(&title), None), (&second, None, Some(hidden))]
        );
        assert_eq!(after.scope(&title, &second), Scope::EveryScreen);
    }

    #[test]
    fn a_change_goes_from_a_screen_to_all_of_them_and_back() {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let [title, garage] = ["title", "garage"].map(|name| name.parse::<DefinitionId>().expect("a name"));
        let piece = PieceName::new(&file, 3);
        let larger = PieceRetouch {
            size: 2.0,
            ..PieceRetouch::NONE
        };
        let mut retouches = Retouches::default();
        retouches.change(&piece, &title, Scope::Screen, larger);
        assert_eq!(retouches.on(&garage, &file, 3), PieceRetouch::NONE);
        retouches.change(&piece, &title, Scope::EveryScreen, larger);
        assert_eq!(retouches.on(&garage, &file, 3), larger);
        retouches.set(piece.clone(), Some(title.clone()), larger);
        retouches.change(&piece, &title, Scope::Screen, PieceRetouch::NONE);
        assert_eq!(retouches.on(&title, &file, 3), PieceRetouch::NONE);
        assert_eq!(retouches.on(&garage, &file, 3), larger);
        retouches.change(&piece, &garage, Scope::EveryScreen, PieceRetouch::NONE);
        assert_eq!(retouches.on(&garage, &file, 3), PieceRetouch::NONE);
    }
}
