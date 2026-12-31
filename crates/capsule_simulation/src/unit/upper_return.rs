use std::collections::BTreeMap;

use capsule_content::definition::borg::part::ShownPart;

use super::AnimationState;

/// Ticks the upper body takes to come back to what the legs play.
const RETURN_TICKS: u32 = 6;

/// How the upper body comes back to what the legs play.
#[derive(Debug, Clone, PartialEq)]
pub struct UpperReturn {
    /// What it goes back to, and the pose it leaves.
    pub animation: AnimationState,
    /// Whether the legs come back with it.
    pub covers_legs: bool,
    /// Part of the model each held part shows in the pose it leaves, when it is not the usual one.
    pub(crate) left_parts: BTreeMap<String, ShownPart>,
}

impl UpperReturn {
    /// The way back from the pose of the upper body alone, which has `left_parts`, to the one of the whole body.
    pub(crate) fn new(
        mut animation: AnimationState,
        left_parts: BTreeMap<String, ShownPart>,
        body: &AnimationState,
    ) -> Self {
        animation.join(body, RETURN_TICKS);
        Self {
            animation,
            covers_legs: false,
            left_parts,
        }
    }

    /// Part of the model each held part shows, unless they are already those of the whole body.
    pub(super) fn shown_parts(&self) -> Option<&BTreeMap<String, ShownPart>> {
        self.animation.is_mostly_left().then_some(&self.left_parts)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_content::definition::borg::BorgDefinition;
    use capsule_model::animation::AnimationClip;

    use super::*;
    use crate::unit::ProfileClip;
    use crate::unit::still_borg::STILL_BORG;

    #[test]
    fn the_upper_body_keeps_its_hands_until_it_is_half_of_the_way_back() {
        let clip = "[clips.slash]\ngroup = 0\nindex = 0";
        let borg: BorgDefinition = toml::from_str(&[STILL_BORG, clip].concat()).expect("a valid borg");
        let clip = ProfileClip {
            definition: borg.clips["slash"].clone(),
            animation: Arc::new(AnimationClip::default()),
            turned: None,
        };
        let mut body = AnimationState::default();
        body.start("slash".into(), &clip);
        let hands = BTreeMap::from([("left".to_owned(), ShownPart::Part(4))]);
        let mut returning = UpperReturn::new(body.clone(), hands.clone(), &body);
        let seen = (0..RETURN_TICKS).map(|_| {
            let shown = returning.shown_parts().cloned();
            returning.animation.advance(1.0);
            shown
        });
        let seen: Vec<_> = seen.collect();
        assert_eq!(
            seen,
            [
                Some(hands.clone()),
                Some(hands.clone()),
                Some(hands),
                None,
                None,
                None
            ]
        );
    }
}
