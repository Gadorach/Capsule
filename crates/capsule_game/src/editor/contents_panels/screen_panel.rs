use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::{FollowedContents, ScreenContents, ScreenGoal};
use egui::{Grid, Ui};

use super::{ContentsTools, KnownScreen};
use crate::editor::EditorQuestion;
use crate::panel_look::{SearchedChoice, writing_menu};
use crate::screen::{AskedMusic, NewMusic, NewMusics};

/// What the player asks about the whole screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenPanelRequest {
    /// Let the player choose a file.
    Ask(EditorQuestion),
    /// Lead there from another screen.
    LeadFrom(DefinitionId),
}

/// The music of a screen that plays the one of its contents.
#[derive(Debug)]
pub struct ScreenMusic<'a> {
    /// The one that is played, if any.
    pub asked: Option<&'a AskedMusic>,
    /// Those that are played instead of others.
    pub musics: &'a mut NewMusics,
}

impl ContentsTools<'_> {
    /// Draws what changes in the whole screen.
    pub fn show_screen(
        &self,
        ui: &mut Ui,
        screen: &KnownScreen,
        contents: &mut ScreenContents,
        music: ScreenMusic,
    ) -> Option<ScreenPanelRequest> {
        let mut request = None;
        let follows = |part| screen.follows.contains(&part);
        Grid::new("screen contents").num_columns(2).show(ui, |ui| {
            self.line(ui, "background", |ui| {
                let mut has_colour = contents.background.is_some();
                if ui.checkbox(&mut has_colour, "").changed() {
                    contents.background = has_colour.then_some([0.0; 3]);
                }
                if let Some(colour) = &mut contents.background {
                    ui.color_edit_button_rgb(colour);
                }
            });
            if follows(FollowedContents::Music) {
                self.line(ui, "music", |ui| request = self.show_music(ui, contents, music));
            }
            if follows(FollowedContents::Back) {
                self.line(ui, "back_button", |ui| {
                    let mut has_way = contents.back.is_some();
                    if ui.checkbox(&mut has_way, "").changed() {
                        contents.back = has_way.then_some(ScreenGoal::Close);
                    }
                });
                if let Some(goal) = &mut contents.back {
                    self.show_goal(ui, "back goal", goal);
                }
            }
        });
        self.show_ways_there(ui, screen)
            .map(ScreenPanelRequest::LeadFrom)
            .or(request)
    }

    fn show_music(
        &self,
        ui: &mut Ui,
        contents: &mut ScreenContents,
        ScreenMusic { asked, musics }: ScreenMusic,
    ) -> Option<ScreenPanelRequest> {
        let none = (None, self.texts.interface("none").to_owned());
        let known = self.things.musics.iter();
        let known = known.map(|(music, label)| (Some(music.clone()), label.clone()));
        let known: Vec<_> = std::iter::once(none).chain(known).collect();
        if self.choose(ui, "screen music", &known, &mut contents.music)
            && let Some(asked) = asked
        {
            musics.set(asked.clone(), None);
        }
        let asked = asked?;
        if let Some(NewMusic::File(file)) = musics.get(asked) {
            ui.weak(file.file_name().unwrap_or_default().to_string_lossy());
        }
        let asks_file = ui.button(self.texts.interface("file")).clicked();
        asks_file.then(|| ScreenPanelRequest::Ask(EditorQuestion::NewMusic(asked.clone())))
    }

    /// Lets the player lead to the screen from one that lets choose among its contents.
    fn show_ways_there(&self, ui: &mut Ui, screen: &KnownScreen) -> Option<DefinitionId> {
        if screen.preview.needs_game {
            return None;
        }
        let ways = self.things.screens.iter().filter(|other| {
            other.id != screen.id
                && !other.preview.needs_game
                && other.follows.contains(&FollowedContents::Choices)
        });
        let ways: Vec<_> = ways
            .map(|other| (other.id.clone(), other.label.clone()))
            .collect();
        let list = SearchedChoice {
            options: &ways,
            hint: self.texts.interface("search"),
        };
        let way = writing_menu(ui, self.texts.interface("lead_there"), |ui| {
            list.list(ui, egui::Id::unique("ways there"), None)
        });
        way.flatten()
    }
}
