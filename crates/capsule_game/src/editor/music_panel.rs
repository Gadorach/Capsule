use capsule_content::library::ContentLibrary;
use egui::{ComboBox, Ui};

use super::EditorQuestion;
use super::music_label::{music_label, music_name};
use crate::interface::InterfaceTexts;
use crate::screen::{AskedMusic, NewMusic, ScreenChanges};

const WIDTH: f32 = 190.0;
const LIST_HEIGHT: f32 = 320.0;

/// The choice of the music of a screen.
#[derive(Debug, Clone, Copy)]
pub struct MusicPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
    /// The music the script of the screen asks for.
    pub asked: &'a AskedMusic,
}

impl MusicPanel<'_> {
    /// Draws the choice, which changes the music at once.
    pub fn show(&self, ui: &mut Ui, changes: &mut ScreenChanges) -> Option<EditorQuestion> {
        let before = changes.musics.get(self.asked).cloned();
        let mut chosen = before.clone();
        let asks_file = ui.horizontal(|ui| {
            ui.label(self.texts.interface("music"));
            ComboBox::from_id_salt("music")
                .width(WIDTH)
                .height(LIST_HEIGHT)
                .selected_text(self.label(before.as_ref()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, self.label(None));
                    for (id, music) in &self.library.musics {
                        let name = music_name(id, music);
                        if name.to_string() != self.asked.name {
                            let known = Some(NewMusic::Known(name));
                            ui.selectable_value(&mut chosen, known, music_label(id, music));
                        }
                    }
                });
            ui.button(self.texts.interface("file")).clicked()
        });
        if chosen != before {
            changes.musics.set(self.asked.clone(), chosen);
        }
        asks_file
            .inner
            .then(|| EditorQuestion::NewMusic(self.asked.clone()))
    }

    /// What is written for the music that is played.
    fn label(&self, music: Option<&NewMusic>) -> String {
        let known = |wanted: &str| {
            let mut musics = self.library.musics.iter();
            let found = musics.find(|(id, music)| music_name(id, music).to_string() == wanted);
            found.map_or_else(|| wanted.to_owned(), |(id, music)| music_label(id, music))
        };
        match music {
            None => format!(
                "{} ({})",
                self.texts.interface("original"),
                known(&self.asked.name)
            ),
            Some(NewMusic::Known(name)) => known(&name.to_string()),
            Some(NewMusic::File(file)) => file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        }
    }
}
