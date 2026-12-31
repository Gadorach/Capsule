use serde::{Deserialize, Serialize};

/// What decides the direction a strike pushes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushOrigin {
    /// The movement of what strikes, such as a projectile.
    Movement,
    /// The way from the one who strikes to the one who is hit.
    #[default]
    Attacker,
    /// The movement of the volume.
    Volume,
    /// The way from the centre of the volume to the centre of what is hit.
    Centres,
    /// The direction the one who strikes looks at.
    Facing,
}
