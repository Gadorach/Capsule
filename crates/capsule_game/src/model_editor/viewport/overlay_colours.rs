//! Colours of what is drawn over a model.

use capsule_render::overlay::OverlayColour;

/// The edges of the surfaces, when nothing else is drawn of them.
pub(super) const WIRE: OverlayColour = OverlayColour::opaque(176, 182, 194);
/// The edges of the surfaces that are drawn too.
pub(super) const WIRE_OVER: OverlayColour = OverlayColour([12, 12, 16, 130]);
/// The bones, from the joint they start from to the one they go to.
pub(super) const BONE: [OverlayColour; 2] = [
    OverlayColour([126, 190, 255, 230]),
    OverlayColour([126, 190, 255, 90]),
];
/// The joints.
pub(super) const JOINT: OverlayColour = OverlayColour([208, 232, 255, 240]);
/// The edges of the geometry the player works on.
pub(super) const EDGE: OverlayColour = OverlayColour([18, 18, 24, 210]);
/// Its vertices.
pub(super) const VERTEX: OverlayColour = OverlayColour::opaque(12, 12, 18);
/// Its faces that are selected.
pub(super) const SELECTED_FACE: OverlayColour = OverlayColour([255, 154, 40, 70]);
/// The last thing that has been selected.
pub(super) const ACTIVE: OverlayColour = OverlayColour::WHITE;
/// The lines a cut would make.
pub(super) const CUT: OverlayColour = OverlayColour::opaque(255, 235, 60);
/// Colours of a vertex, from the ones a joint does not carry to those it carries alone.
pub(super) const WEIGHTS: [OverlayColour; 5] = [
    OverlayColour([24, 40, 160, 190]),
    OverlayColour([20, 150, 190, 190]),
    OverlayColour([40, 190, 70, 190]),
    OverlayColour([235, 205, 40, 190]),
    OverlayColour([225, 45, 35, 190]),
];
/// How far what is around the selection follows it.
pub(super) const REACH: OverlayColour = OverlayColour([220, 220, 230, 200]);
