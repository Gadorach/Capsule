use egui::Color32;

pub(super) const BACKGROUND: Color32 = Color32::from_rgb(28, 29, 33);
/// What comes after the last frame.
pub(super) const OUTSIDE: Color32 = Color32::from_rgb(22, 22, 25);
/// Every second line.
pub(super) const STRIPE: Color32 = Color32::from_rgb(33, 34, 39);
pub(super) const MARK: Color32 = Color32::from_rgb(58, 60, 68);
pub(super) const NUMBER: Color32 = Color32::from_rgb(170, 173, 182);
/// The lines the game does not follow.
pub(super) const UNPLAYED: Color32 = Color32::from_rgb(98, 100, 108);
pub(super) const KEY: Color32 = Color32::from_rgb(214, 216, 222);
pub(super) const KEY_LINE: Color32 = Color32::from_rgb(20, 20, 22);
pub(super) const CHOSEN: Color32 = Color32::from_rgb(255, 152, 38);
pub(super) const HEAD: Color32 = Color32::from_rgb(92, 160, 255);
/// The colours of X, Y and Z.
pub(super) const AXES: [Color32; 3] = [
    Color32::from_rgb(230, 92, 92),
    Color32::from_rgb(126, 200, 92),
    Color32::from_rgb(98, 142, 240),
];
