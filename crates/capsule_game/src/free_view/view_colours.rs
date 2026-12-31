//! Colours of what is drawn over what an editor shows.

use capsule_render::overlay::OverlayColour;
use glam::Vec3;

/// Colour behind everything.
pub const BACKGROUND: Vec3 = Vec3::new(0.16, 0.17, 0.19);
/// The axes, X, Y and Z.
pub const AXIS_COLOURS: [OverlayColour; 3] = [
    OverlayColour::opaque(229, 72, 77),
    OverlayColour::opaque(110, 190, 62),
    OverlayColour::opaque(66, 133, 235),
];
/// The lines of the floor.
pub(super) const FLOOR_COLOUR: OverlayColour = OverlayColour([150, 150, 160, 70]);
/// The lines of the floor that are ten squares away from one another.
pub(super) const FLOOR_TENS_COLOUR: OverlayColour = OverlayColour([170, 170, 180, 150]);
/// What is selected.
pub const SELECTED_COLOUR: OverlayColour = OverlayColour::opaque(255, 154, 40);
