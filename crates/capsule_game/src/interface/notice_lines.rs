use egui::{Align2, Area, Frame, Id, RichText, Ui, Vec2};

const TEXT_SIZE: f32 = 18.0;
/// Distance between the border of the window and what is told.
const MARGIN: f32 = 24.0;
/// Size of the number of pictures, and its distance to the corner of the window.
const COUNT_SIZE: f32 = 11.0;
const COUNT_MARGIN: f32 = 4.0;

/// Where something is told over the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticePlace {
    /// What happens in the game, in the middle of the top.
    Game,
    /// What comes from the friends of the player, in the right corner of the top.
    Friends,
}

impl NoticePlace {
    const fn name(self) -> &'static str {
        match self {
            Self::Game => "game notices",
            Self::Friends => "friend notices",
        }
    }

    const fn corner(self) -> (Align2, Vec2) {
        match self {
            Self::Game => (Align2::CENTER_TOP, Vec2::new(0.0, MARGIN)),
            Self::Friends => (Align2::RIGHT_TOP, Vec2::new(-MARGIN, MARGIN)),
        }
    }
}

/// Writes how many pictures there are in a second, in the corner above what comes from the friends.
pub fn show_picture_rate(ui: &Ui, rate: u32) {
    Area::new(Id::unique("picture rate"))
        .anchor(Align2::RIGHT_TOP, Vec2::new(-COUNT_MARGIN, COUNT_MARGIN))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            ui.label(RichText::new(rate.to_string()).size(COUNT_SIZE).strong());
        });
}

/// Tells some lines over the game, which nothing touches, or nothing when there are none.
pub fn show_notice_lines(ui: &Ui, place: NoticePlace, lines: Vec<String>) {
    if lines.is_empty() {
        return;
    }
    let (corner, offset) = place.corner();
    Area::new(Id::unique(place.name()))
        .anchor(corner, offset)
        .interactable(false)
        .show(ui.ctx(), |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                for line in lines {
                    ui.label(RichText::new(line).size(TEXT_SIZE));
                }
            });
        });
}
