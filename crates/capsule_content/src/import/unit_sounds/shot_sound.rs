use crate::definition::audio::SoundName;

/// What is heard when something is shot, by the number of its record: those under 0 are silent.
pub(in crate::import) fn shot_sound(number: i16) -> Option<SoundName> {
    (number >= 0).then(|| SoundName::Number(number.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_without_a_number_is_silent() {
        assert_eq!(shot_sound(6), Some(SoundName::Number(6)));
        assert_eq!(shot_sound(-1), None);
    }
}
