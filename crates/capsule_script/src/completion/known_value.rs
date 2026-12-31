use toml::Value;

/// What is known of a value a script uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum KnownValue<'a> {
    /// Nothing.
    Unknown,
    /// What the function is called on.
    This,
    /// Its type.
    Type(&'a str),
    /// Itself, as the content of the game tells it.
    Content(&'a Value),
}
