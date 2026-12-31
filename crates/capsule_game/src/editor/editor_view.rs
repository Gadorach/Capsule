use egui::{Pos2, Rect, Vec2};

use super::pieces::EditedScreen;
use super::{EditedMod, EditorFolders};
use crate::activity::GameSession;
use crate::drawing::PictureLayout;
use crate::interface::InterfaceTexts;

/// What the editor works on.
#[derive(Debug)]
pub struct EditorView<'a> {
    /// The game.
    pub session: &'a mut GameSession,
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Where the picture of the game is in the window.
    pub layout: PictureLayout,
    /// Where what changes is written.
    pub folders: &'a EditorFolders,
    /// The mod that receives the files of the player and what the screens have besides their scripts.
    pub receiver: &'a EditedMod,
}

impl EditorView<'_> {
    /// The screen that is there, as the content tells it.
    pub fn edited_screen(&self) -> Option<EditedScreen<'_>> {
        let id = self.session.screen()?.id();
        let told = self.session.library().screens.get(id);
        Some(EditedScreen {
            id,
            told: told.map(|screen| &screen.contents),
        })
    }

    /// Where the picture of the game is, a point having the given number of pixels.
    pub fn picture(&self, pixels_per_point: f32) -> Rect {
        let points = |[across, down]: [u32; 2]| Vec2::new(across as f32, down as f32) / pixels_per_point;
        Rect::from_min_size(Pos2::ZERO + points(self.layout.corner), points(self.layout.size))
    }

    /// Width of the picture of the game divided by its height.
    pub fn aspect_ratio(&self) -> f32 {
        let [width, height] = self.layout.size;
        width as f32 / height as f32
    }
}
