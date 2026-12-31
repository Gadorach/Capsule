use capsule_content::definition::contents::{LayerPlace, ScreenContents};

/// Gives a piece another name, unless another one has it, and tells whether it has it.
pub fn rename_piece(contents: &mut ScreenContents, from: &str, to: &str) -> bool {
    if to.is_empty() || contents.pieces.contains_key(to) {
        return false;
    }
    let Some(piece) = contents.pieces.remove(from) else {
        return false;
    };
    contents.pieces.insert(to.to_owned(), piece);
    let along = contents
        .pieces
        .values_mut()
        .filter_map(|piece| piece.follows.as_mut());
    along
        .filter(|followed| *followed == from)
        .for_each(|followed| to.clone_into(followed));
    for choice in contents.choices.values_mut() {
        let followers = choice.followers_mut().filter_map(Option::as_mut);
        followers
            .filter(|follower| *follower == from)
            .for_each(|follower| to.clone_into(follower));
        if choice.piece == from {
            to.clone_into(&mut choice.piece);
        }
    }
    true
}

/// Gives a layer another name, unless another one has it, and tells whether it has it.
pub fn rename_layer(contents: &mut ScreenContents, from: &str, to: &str) -> bool {
    if to.is_empty() || contents.layers.contains_key(to) {
        return false;
    }
    let Some(layer) = contents.layers.remove(from) else {
        return false;
    };
    contents.layers.insert(to.to_owned(), layer);
    let former = LayerPlace::Added(from.to_owned());
    let pieces = contents.pieces.values_mut().filter(|piece| piece.layer == former);
    pieces.for_each(|piece| piece.layer = LayerPlace::Added(to.to_owned()));
    true
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_content::definition::contents::{AddedPiece, ScreenGoal, ShownThing};

    use super::*;
    use crate::editor::new_pieces::{LayerKind, add_layer, new_choice};

    #[test]
    fn what_names_something_follows_its_new_name() {
        let mut contents = ScreenContents::default();
        let layer = add_layer(&mut contents, LayerKind::Flat, "Layer");
        for name in ["gear", "word"] {
            let file = AssetReference::whole("gear.png".to_owned().try_into().expect("a file"));
            let piece = AddedPiece::new(layer.clone(), ShownThing::Picture(file));
            contents.pieces.insert(name.to_owned(), piece);
        }
        let choice = new_choice(&contents, "gear", ScreenGoal::Close);
        contents.choices.insert("gear".to_owned(), choice);
        contents.pieces.get_mut("word").expect("a word").follows = Some("gear".to_owned());
        assert!(!rename_piece(&mut contents, "gear", "word") && !rename_piece(&mut contents, "gear", ""));
        assert!(rename_piece(&mut contents, "gear", "wheel"));
        assert_eq!(contents.choices["gear"].piece, "wheel");
        assert_eq!(contents.pieces["word"].follows.as_deref(), Some("wheel"));
        assert!(rename_layer(&mut contents, "Layer", "front"));
        let place = LayerPlace::Added("front".to_owned());
        assert!(contents.pieces.values().all(|piece| piece.layer == place));
        assert!(!rename_layer(&mut contents, "Layer", "back"));
    }
}
