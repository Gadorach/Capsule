//! What a file does not have to say of a definition.

/// Whether something is as it is when nothing is said of it.
pub fn is_unset<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Whether something is multiplied by one.
pub fn is_whole(share: &f32) -> bool {
    *share == 1.0
}

/// Whether each part of something is multiplied by one.
pub fn is_wholly_whole(shares: &[f32; 3]) -> bool {
    *shares == [1.0; 3]
}
