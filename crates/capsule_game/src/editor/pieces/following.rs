use capsule_content::definition::contents::{AddedPiece, ScreenContents};
use glam::Vec3;

use super::piece_values::rounded;

/// Whether a piece can follow another one, which must not follow it itself.
pub fn can_follow(contents: &ScreenContents, piece: &str, followed: &str) -> bool {
    let mut current = Some(followed);
    for _ in 0..=contents.pieces.len() {
        let Some(name) = current else {
            return true;
        };
        if name == piece {
            return false;
        }
        current = contents
            .pieces
            .get(name)
            .and_then(|piece| piece.follows.as_deref());
    }
    false
}

/// Makes a piece follow another one, or nothing, from where it is.
///
/// `seen` gives where a piece that tells no place is in its layer.
pub fn follow(
    contents: &mut ScreenContents,
    piece: &str,
    followed: Option<String>,
    seen: &impl Fn(&str) -> Vec3,
) {
    let origin = followed
        .as_deref()
        .map(|followed| place_of(contents, followed, seen));
    let place = place_of(contents, piece, seen) - origin.unwrap_or_default();
    if let Some(described) = contents.pieces.get_mut(piece) {
        described.place = Some(rounded(place).into());
        described.follows = followed;
    }
}

/// Leaves the pieces that follow one that is about to go away where they are.
///
/// `seen` gives where a piece that tells no place is in its layer.
pub fn let_go(
    contents: &mut ScreenContents,
    is_going: impl Fn(&str, &AddedPiece) -> bool,
    seen: &impl Fn(&str) -> Vec3,
) {
    let pieces = &contents.pieces;
    let goes = |name: &str| pieces.get(name).is_some_and(|piece| is_going(name, piece));
    let left = pieces.iter().filter(|(name, piece)| {
        let followed = piece.follows.as_deref();
        followed.is_some_and(goes) && !goes(name)
    });
    for name in left.map(|(name, _)| name.clone()).collect::<Vec<_>>() {
        follow(contents, &name, None, seen);
    }
}

/// Where a piece is in its layer.
fn place_of(contents: &ScreenContents, name: &str, seen: &impl Fn(&str) -> Vec3) -> Vec3 {
    let mut place = Vec3::ZERO;
    let mut current = Some(name);
    for _ in 0..contents.pieces.len() {
        let known = current.and_then(|name| contents.pieces.get_key_value(name));
        let Some((name, piece)) = known else {
            break;
        };
        place += match (piece.place, &piece.follows) {
            (Some(place), _) => place.into(),
            (None, Some(_)) => Vec3::ZERO,
            (None, None) => seen(name),
        };
        current = piece.follows.as_deref();
    }
    place
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_content::definition::contents::{LayerPlace, ShownThing};

    use super::*;

    fn contents(names: &[&str]) -> ScreenContents {
        let file = AssetReference::whole("gear.png".to_owned().try_into().expect("a file"));
        let piece = AddedPiece::new(LayerPlace::OfScript(0), ShownThing::Picture(file));
        let pieces = names.iter().map(|name| ((*name).to_owned(), piece.clone()));
        ScreenContents {
            pieces: pieces.collect(),
            ..ScreenContents::default()
        }
    }

    fn seen(name: &str) -> Vec3 {
        if name == "gear" { Vec3::X } else { Vec3::ONE }
    }

    #[test]
    fn a_piece_stays_where_it_is_when_it_follows_another_one_and_when_it_does_not_any_more() {
        let mut contents = contents(&["gear", "word"]);
        follow(&mut contents, "word", Some("gear".to_owned()), &seen);
        let word = &contents.pieces["word"];
        assert_eq!(
            (word.follows.as_deref(), word.place),
            (Some("gear"), Some([0.0, 1.0, 1.0]))
        );
        let_go(&mut contents, |name, _| name == "word", &seen);
        assert_eq!(contents.pieces["word"].follows.as_deref(), Some("gear"));
        contents.pieces.get_mut("gear").expect("the gear").place = Some([2.0, 0.0, 0.0]);
        let_go(&mut contents, |name, _| name == "gear", &seen);
        let word = &contents.pieces["word"];
        assert_eq!((&word.follows, word.place), (&None, Some([2.0, 1.0, 1.0])));
    }

    #[test]
    fn pieces_never_follow_each_other_in_a_circle() {
        let mut contents = contents(&["first", "second", "third"]);
        assert!(can_follow(&contents, "first", "second") && !can_follow(&contents, "first", "first"));
        for (piece, followed) in [("second", "first"), ("third", "second")] {
            follow(&mut contents, piece, Some(followed.to_owned()), &seen);
        }
        assert!(can_follow(&contents, "third", "first") && !can_follow(&contents, "first", "third"));
    }
}
