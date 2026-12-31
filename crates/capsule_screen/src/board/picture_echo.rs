use glam::Vec2;

/// The previous picture, shown again over each one.
///
/// It carries its own echo, so that what moves leaves a trail that fades towards the middle of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureEcho {
    /// How much of it is seen, from 0 to 1.
    pub opacity: f32,
    /// Width and height it is shown with, in the middle of the screen, 1 being those of the screen.
    pub size: Vec2,
}
