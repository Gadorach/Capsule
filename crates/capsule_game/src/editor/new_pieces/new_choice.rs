use capsule_content::definition::contents::{AddedChoice, ScreenContents, ScreenGoal};

/// A choice shown by a piece, after all the others.
pub fn new_choice(contents: &ScreenContents, piece: &str, goal: ScreenGoal) -> AddedChoice {
    let orders = contents.choices.values().map(|choice| choice.order);
    AddedChoice {
        order: orders.fold(0.0, |next: f32, order| next.max(order + 1.0)),
        ..AddedChoice::new(piece.to_owned(), goal)
    }
}

/// Forgets the choices whose pieces are not there any more, and what came and went with the others.
pub fn forget_choices(contents: &mut ScreenContents) {
    let ScreenContents { pieces, choices, .. } = contents;
    choices.retain(|_, choice| pieces.contains_key(&choice.piece));
    let followers = choices.values_mut().flat_map(AddedChoice::followers_mut);
    for follower in followers {
        follower.take_if(|follower| !pieces.contains_key(follower));
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_content::definition::contents::{AddedPiece, LayerPlace, ShownThing};

    use super::*;

    #[test]
    fn choices_come_one_after_the_other_and_go_with_their_pieces() {
        let mut contents = ScreenContents::default();
        for name in ["first", "second"] {
            let choice = new_choice(&contents, name, ScreenGoal::Close);
            contents.choices.insert(name.to_owned(), choice);
        }
        assert_eq!(contents.choices["first"].order, 0.0);
        assert_eq!(contents.choices["second"].order, 1.0);
        let file = AssetReference::whole("gear.png".to_owned().try_into().expect("a file"));
        let piece = AddedPiece::new(LayerPlace::OfScript(0), ShownThing::Picture(file));
        contents.pieces.insert("second".to_owned(), piece);
        let second = contents.choices.get_mut("second").expect("a choice");
        (second.ring, second.label) = (Some("first".to_owned()), Some("second".to_owned()));
        forget_choices(&mut contents);
        assert_eq!(contents.choices.keys().collect::<Vec<_>>(), ["second"]);
        let second = &contents.choices["second"];
        assert_eq!((&second.ring, second.label.as_deref()), (&None, Some("second")));
    }
}
