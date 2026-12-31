use std::collections::BTreeSet;
use std::time::Instant;

use anyhow::Context as _;
use capsule_audio::mixer::Levels;
use capsule_content::definition::common::DefinitionId;
use capsule_network::account::PlayerName;
use capsule_render::model::ModelStore;
use capsule_render::renderer::DrawTarget;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::{PORT_COUNT, ScreenButton};
use egui::{Align2, Id, RichText, Ui, Vec2, Window};
use tracing::{error, warn};
use wgpu::CommandEncoder;

use super::{ComputerDesk, FileQuestion, PlayingRequest, Senses};
use crate::activity::{ActivityError, ContentChange, FirstActivity, GameSession, SessionPace, TickOutcome};
use crate::drawing::{PictureLayout, PicturePainter};
use crate::editor::{EditorFolders, NextScreen};
use crate::input::{ControlPorts, ControlSheet, RumblePlayer};
use crate::interface::{BattleMenu, InterfaceTexts, KeyLabels, MenuContent, MenuRequest};
use crate::screen::ScreenView;
use crate::settings::{DisplaySettings, SavedBattle};
use crate::workshop::{EditorPlace, EditorTab, Workshop, WorkshopRequest, WorkshopView};

const TITLE_SIZE: f32 = 22.0;
/// Greatest width of the message that tells a failure.
const FAILURE_WIDTH: f32 = 520.0;

/// What is over the game.
#[derive(Debug, Clone, Copy)]
pub(super) struct Overlay<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Numbers of samples per pixel the graphics card has.
    pub samples: &'a [u32],
    /// The keys.
    pub controls: ControlSheet<'a>,
    /// The friends who want the player in their party.
    pub invitations: &'a [PlayerName],
    /// Whoever the player has to play a battle that counts against, if they have to.
    pub summoned: Option<&'a PlayerName>,
    /// Whether another disc is being read.
    pub is_loading: bool,
    /// Where the picture of the game is in the window.
    pub layout: PictureLayout,
    /// Where the editors write.
    pub editor: &'a EditorFolders,
    /// Where the models go.
    pub models: &'a ModelStore,
}

/// The game once its disc is known.
#[derive(Debug)]
pub(super) struct Playing {
    session: GameSession,
    senses: Senses,
    /// How loud each kind of sound is, or nothing when nothing is heard.
    levels: Option<Levels>,
    pace: SessionPace,
    title: DefinitionId,
    /// Whether the button that pauses a battle was down for the last picture.
    was_start_down: bool,
    menu: BattleMenu,
    /// What the screens change of the computer.
    computer: ComputerDesk,
    /// The editors, while they are open.
    workshop: Option<Workshop>,
    /// The editor that was shown last.
    last_tab: EditorTab,
    /// Whether the game rests, something else being heard instead of it.
    is_resting: bool,
    /// Other mods and additions the editors ask for since the last call.
    content_change: Option<ContentChange>,
    /// What the player has asked the menu, while it is being loaded.
    asked: Option<MenuRequest>,
    /// Why the game cannot go on from where it is.
    failure: Option<String>,
    /// The battle the player has just chosen.
    chosen: Option<SavedBattle>,
}

impl Playing {
    /// Starts to play.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the sounds, or when the patterns of the controllers are not valid.
    pub(super) fn new(
        session: GameSession,
        title: DefinitionId,
        levels: Option<Levels>,
        now: Instant,
    ) -> anyhow::Result<Self> {
        let rumble = RumblePlayer::new(session.library());
        let rumble = rumble.context("cannot use the vibration of the controllers")?;
        Ok(Self {
            senses: Senses::new(&session, levels, rumble)?,
            pace: SessionPace::new(&session, now),
            session,
            levels,
            title,
            was_start_down: false,
            menu: BattleMenu::default(),
            computer: ComputerDesk::default(),
            workshop: None,
            last_tab: EditorTab::default(),
            is_resting: false,
            content_change: None,
            asked: None,
            failure: None,
            chosen: None,
        })
    }

    /// The game itself.
    pub(super) const fn session(&self) -> &GameSession {
        &self.session
    }

    /// Tells the width and the height of the window, in pixels.
    pub(super) fn fit_window(&mut self, window: [u32; 2]) {
        self.session.fit_window(window);
    }

    /// Whether the menu or a message takes the keyboard and the mouse.
    pub(super) const fn has_menu(&self) -> bool {
        self.menu.is_open() || self.failure.is_some() || self.is_edited()
    }

    /// Whether the editors are open.
    pub(super) const fn is_edited(&self) -> bool {
        self.workshop.is_some()
    }

    /// Whether the game goes on with the scripts of the editor.
    pub(super) fn is_trying(&self) -> bool {
        self.workshop.is_some() && self.session.is_trying()
    }

    /// The editors, while they are open.
    pub(super) const fn workshop(&self) -> Option<&Workshop> {
        self.workshop.as_ref()
    }

    /// The editors, while they are open, to give them something.
    pub(super) const fn workshop_mut(&mut self) -> Option<&mut Workshop> {
        self.workshop.as_mut()
    }

    /// Opens the editors on something.
    pub(super) fn open_editors(&mut self, place: EditorPlace) {
        let last = self.last_tab;
        self.workshop
            .get_or_insert_with(|| Workshop::on(last))
            .go_to(place);
    }

    /// Opens the editors as they were in a game that this one takes the place of.
    pub(super) fn take_over(&mut self, former: &mut Self) {
        self.last_tab = former.last_tab;
        self.workshop = former.workshop.take();
        if let Some(next) = self.workshop.as_mut().and_then(Workshop::catch_up) {
            self.go_to(next);
        }
    }

    /// Goes to another screen to edit, what the player does being left as it is.
    fn go_to(&mut self, next: NextScreen) {
        if let Err(failure) = self.session.show(next.screen, next.arguments) {
            self.refuse(failure);
        }
    }

    /// Writes what the editors have changed, as the game ends.
    pub(super) fn close(&mut self, folders: &EditorFolders, texts: &InterfaceTexts) {
        if let Some(workshop) = &mut self.workshop {
            workshop.save(&mut self.session, folders, texts);
        }
    }

    /// Whether the next key is for the menu or for the screen, whatever it does elsewhere.
    pub(super) const fn is_waiting_for_key(&self) -> bool {
        self.menu.is_waiting_for_key() || self.computer.is_waiting()
    }

    /// Takes the battle the player has chosen since the last call.
    pub(super) const fn take_chosen(&mut self) -> Option<SavedBattle> {
        self.chosen.take()
    }

    /// Takes the mods and the additions the player has asked for since the last call.
    pub(super) fn take_content_change(&mut self) -> Option<ContentChange> {
        self.content_change
            .take()
            .or_else(|| self.session.take_content_change())
    }

    /// Takes what prevents the game from going on, if something does.
    pub(super) const fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }

    /// Tells what prevents the game from going on from where it is.
    pub(super) fn stop(&mut self, failure: String) {
        self.failure = Some(failure);
        self.senses.rumble.stop();
        self.hush(true);
    }

    /// Shows in the menu, or in the editors, why something else is impossible.
    pub(super) fn report(&mut self, failure: String) {
        match &mut self.workshop {
            Some(workshop) => workshop.report(failure),
            None => self.menu.report(failure),
        }
    }

    /// Makes the game go on until a moment.
    pub(super) fn advance(&mut self, now: Instant, controls: &ControlPorts, asks_menu: bool) {
        let start = controls.together().buttons.contains(ScreenButton::Start);
        let pauses = start && !self.was_start_down && self.session.is_chosen_battle();
        self.was_start_down = start;
        if let Some(workshop) = self.workshop.as_mut().filter(|_| self.failure.is_none()) {
            if asks_menu && let Some(WorkshopRequest::Close(ahead)) = workshop.leave() {
                self.close_editors(ahead);
            }
        } else if (asks_menu || pauses) && self.failure.is_none() && !self.is_waiting_for_key() {
            self.toggle_menu();
        }
        if let Some(workshop) = &mut self.workshop {
            workshop.advance(now);
        }
        let is_rehearsed = self.workshop.as_ref().is_some_and(Workshop::is_rehearsing);
        let is_trying = self.is_trying();
        if self.is_edited() && !is_trying && self.session.is_loading() {
            if let Err(failure) = self.session.arrive() {
                self.refuse(failure);
            }
            self.pace.skip_to(now);
            return;
        }
        if self.has_menu() && ((!is_rehearsed && !is_trying) || self.failure.is_some()) {
            self.senses.rumble.stop();
            self.pace.skip_to(now);
            self.follow_menu();
            return;
        }
        let mut idle = ControlPorts::default();
        idle.plug_those_of(controls);
        let controls = if is_rehearsed { &idle } else { controls };
        let senses = &mut self.senses;
        let outcome = self
            .pace
            .advance(&mut self.session, now, |session| -> anyhow::Result<TickOutcome> {
                let inputs = session.inputs(controls)?;
                session.advance(&inputs)?;
                senses.follow(session)?;
                Ok(TickOutcome::Run)
            });
        match (outcome, &mut self.workshop) {
            (Ok(()), _) => {}
            (Err(failure), Some(workshop)) if is_trying => workshop.fail(&failure, &mut self.session),
            // What the player was doing has nothing to do with it.
            (Err(failure), Some(workshop)) if self.session.go_back() => {
                warn!("the screen cannot go on: {failure:?}");
                workshop.report(format!("{failure:#}"));
            }
            (Err(failure), _) => {
                error!("the game cannot go on: {failure:?}");
                self.stop(format!("{failure:#}"));
            }
        }
        self.follow_editors();
        self.follow_trial(is_trying);
    }

    /// Gives the game back what was heard before the scripts were tried, once they are not any more.
    fn follow_trial(&mut self, was_trying: bool) {
        if !was_trying || self.is_trying() {
            return;
        }
        self.senses.rumble.stop();
        let orders = self.session.take_sounds();
        if let Err(failure) = self.senses.sounds.advance(orders, self.session.tick_rate()) {
            warn!("the sounds from before the trial are lost: {failure:?}");
        }
    }

    /// The controllers that vibrate.
    pub(super) fn shaken(&self) -> [bool; PORT_COUNT] {
        self.senses.rumble.shaken()
    }

    /// Opens the menu on the current battle, or closes it.
    fn toggle_menu(&mut self) {
        self.menu.toggle(self.session.setup());
        self.hush(self.menu.is_open());
    }

    /// Goes back from the editors to the game, which shows what has been changed.
    ///
    /// The content is read again when mods have something new, these being on.
    fn close_editors(&mut self, ahead: BTreeSet<DefinitionId>) {
        let Some(workshop) = self.workshop.take() else {
            return;
        };
        self.last_tab = workshop.tab();
        self.session.go_back();
        self.follow_editors();
        if !ahead.is_empty() {
            return self.read_again(ahead);
        }
        let changed = workshop.end();
        if !changed.is_empty()
            && let Err(failure) = self.session.renew_models(&changed)
        {
            self.refuse(failure);
        }
    }

    /// Asks for the content of the game again, some mods being on, to go back to the same place if it can be.
    fn read_again(&mut self, modifications: BTreeSet<DefinitionId>) {
        let mut choices = self.session.library().paths.choices.clone();
        choices
            .modifications
            .extend(modifications.into_iter().map(|id| (id, true)));
        let place = self.session.place();
        self.content_change = Some(ContentChange {
            choices,
            first: place.unwrap_or_else(|| FirstActivity::screen(self.title.clone())),
        });
    }

    /// Asks what becomes of what is not written before the program ends, and tells whether nothing is.
    pub(super) fn quit(&mut self) -> bool {
        self.workshop.as_mut().is_none_or(Workshop::quit)
    }

    /// What the player hears and feels of a game that other computers play too, as loud and as strong as in this one.
    ///
    /// # Errors
    /// Fails when the system refuses the thread that reads the sounds.
    pub(super) fn senses_in(&self, session: &GameSession, port: usize) -> anyhow::Result<Senses> {
        let mut senses = Senses::new(session, self.levels, self.senses.rumble.moved_to(port))?;
        if let Some(mix) = self.senses.sounds.mix() {
            senses.sounds.obey(&SoundOrder::Mix(mix));
        }
        Ok(senses)
    }

    /// Goes on after a rest, what is held doing nothing until it is pressed again.
    pub(super) fn wake(&mut self, now: Instant, controls: &ControlPorts) {
        if let Some(screen) = self.session.screen_mut() {
            screen.resume(controls.screen_ports());
        }
        self.pace.skip_to(now);
        self.follow_editors();
    }

    /// Rests while something else is played.
    pub(super) fn rest(&mut self) {
        self.senses.rumble.stop();
        self.take_rest(true);
        if let Some(workshop) = &mut self.workshop {
            workshop.rest();
        }
    }

    /// Makes the game quiet under the editors, unless they show it or try other scripts in it.
    fn follow_editors(&mut self) {
        let is_under = |workshop: &Workshop| workshop.tab() != EditorTab::Screens;
        self.take_rest(self.workshop.as_ref().is_some_and(is_under) && !self.session.is_on_trial());
    }

    fn take_rest(&mut self, is_resting: bool) {
        if self.is_resting != is_resting {
            self.is_resting = is_resting;
            self.senses.sounds.rest(is_resting);
        }
    }

    fn hush(&mut self, is_hushed: bool) {
        self.senses.sounds.obey(&if is_hushed {
            SoundOrder::Hush
        } else {
            SoundOrder::Unhush
        });
    }

    /// Goes on with what the player has asked once it is loaded.
    fn follow_menu(&mut self) {
        let Some(request) = &self.asked else {
            return;
        };
        let has_battle = matches!(request, MenuRequest::Start(_));
        match self.session.arrive() {
            Ok(false) => {}
            Ok(true) => {
                self.asked = None;
                self.failure = None;
                if self.menu.is_open() {
                    self.toggle_menu();
                } else {
                    self.hush(false);
                }
                if has_battle {
                    self.chosen = Some(SavedBattle::from(self.session.setup()));
                }
            }
            Err(failure) => {
                self.asked = None;
                self.refuse(failure);
            }
        }
    }

    /// Goes where the player meets the others unless they are there, and tells whether nothing keeps them from it any more.
    pub(super) fn meet_others(&mut self, place: &DefinitionId) -> bool {
        let is_free = self.workshop.is_none() && self.failure.is_none() && self.asked.is_none();
        let played = self.session.played_screen().map(ScreenView::id);
        if !is_free || self.session.is_loading() {
            return false;
        }
        if played != Some(place) {
            if !self.menu.is_open() {
                self.toggle_menu();
            }
            // Nobody asks it to the menu, which waits all the same until the screen is there.
            let _ = self.obey(MenuRequest::Meet);
        }
        true
    }

    /// Starts what the player asks the menu, once what was asked before is there, or gives what the program does.
    fn obey(&mut self, request: MenuRequest) -> Option<PlayingRequest> {
        let outcome = match &request {
            MenuRequest::Quit => return Some(PlayingRequest::Quit),
            MenuRequest::ChooseDisc => return Some(PlayingRequest::Choose(FileQuestion::Disc)),
            MenuRequest::ChangeControls(change) => {
                return Some(PlayingRequest::ChangeControls(change.clone()));
            }
            _ if self.asked.is_some() => return None,
            MenuRequest::Resume => {
                self.toggle_menu();
                return None;
            }
            MenuRequest::OpenEditors => {
                self.toggle_menu();
                self.workshop = Some(Workshop::on(self.last_tab));
                self.follow_editors();
                return None;
            }
            MenuRequest::Start(setup) => self.session.fight(setup.clone()),
            MenuRequest::Title => self.session.open(self.title.clone()),
            MenuRequest::Join(_) | MenuRequest::Meet => {
                let service = self.session.library().services.values().next();
                self.session.open(service?.screen.clone())
            }
        };
        if let Err(failure) = outcome {
            self.refuse(failure);
            return None;
        }
        let friend = match &request {
            MenuRequest::Join(name) => Some(PlayingRequest::Join(name.clone())),
            _ => None,
        };
        self.asked = Some(request);
        friend
    }

    /// Tells why what the player has asked is impossible.
    fn refuse(&mut self, failure: ActivityError) {
        let failure = anyhow::Error::from(failure);
        warn!("the request of the menu is impossible: {failure:?}");
        let text = format!("{failure:#}");
        if self.failure.is_some() {
            self.failure = Some(text);
        } else {
            self.report(text);
        }
    }

    /// Draws the game.
    pub(super) fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
    ) {
        let workshop = self.workshop.as_ref();
        let screen = self.session.screen();
        if !workshop.is_some_and(|workshop| workshop.draw(painter, encoder, target, screen)) {
            self.session.draw(painter, encoder, target, self.pace.share());
        }
    }

    /// Draws what is over the game, and gives what the player asks.
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        overlay: Overlay,
        display: &mut DisplaySettings,
    ) -> Option<PlayingRequest> {
        let Overlay {
            texts,
            samples,
            controls,
            invitations,
            summoned,
            is_loading,
            ..
        } = overlay;
        if let Some(failure) = &self.failure {
            let request = show_failure(ui, texts, failure)?;
            return self.obey(request);
        }
        if self.workshop.is_some() {
            return self.show_editors(ui, overlay);
        }
        let content = MenuContent {
            library: self.session.library(),
            texts,
            samples,
            controls,
            invitations,
            summoned,
            is_loading: is_loading || self.asked.is_some(),
        };
        let labels = KeyLabels {
            texts,
            sheet: controls,
        };
        let screen = self.session.played_screen();
        let change = self.computer.follow(screen, &labels, samples, display);
        let request = self.menu.show(ui, content, display);
        let request = request.and_then(|request| self.obey(request));
        request.or_else(|| change.map(PlayingRequest::ChangeControls))
    }

    /// Draws the editors, and gives what they need from the program.
    fn show_editors(&mut self, ui: &Ui, overlay: Overlay) -> Option<PlayingRequest> {
        let was_trying = self.is_trying();
        let workshop = self.workshop.as_mut()?;
        let before = self.session.screen().and_then(ScreenView::music);
        let request = workshop.show(
            ui,
            &mut WorkshopView {
                session: &mut self.session,
                texts: overlay.texts,
                layout: overlay.layout,
                folders: overlay.editor,
                models: overlay.models,
                levels: self.levels,
                is_loading: overlay.is_loading,
            },
        );
        let has_screens = workshop.tab() == EditorTab::Screens;
        self.follow_editors();
        self.follow_trial(was_trying);
        let music = self.session.screen().and_then(ScreenView::music);
        if let Some(music) = music.filter(|music| has_screens && before.as_ref() != Some(music)) {
            self.senses.sounds.play_music(music.request(None));
        }
        match request? {
            WorkshopRequest::Choose(question) => return Some(PlayingRequest::Choose(question)),
            WorkshopRequest::Try(trial) => return Some(PlayingRequest::Try(trial)),
            WorkshopRequest::Quit => return Some(PlayingRequest::Quit),
            WorkshopRequest::Show(next) => self.go_to(next),
            WorkshopRequest::Reload(modifications) => self.read_again(modifications),
            WorkshopRequest::Close(ahead) => self.close_editors(ahead),
        }
        None
    }
}

/// Tells what has stopped the game, and what can be done.
fn show_failure(ui: &Ui, texts: &InterfaceTexts, failure: &str) -> Option<MenuRequest> {
    Window::new(RichText::new(texts.interface("failure")).size(TITLE_SIZE))
        .id(Id::unique("failure"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .default_width(FAILURE_WIDTH)
        .show(ui.ctx(), |ui| {
            ui.label(failure);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(texts.interface("title")).clicked() {
                    return Some(MenuRequest::Title);
                }
                let quit = ui.button(texts.interface("quit"));
                quit.clicked().then_some(MenuRequest::Quit)
            })
            .inner
        })?
        .inner?
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_content::definition::PictureDefinition;
    use capsule_screen::saved::SavedSlots;
    use capsule_simulation::battle::UnitThreads;

    use super::*;
    use crate::activity::SessionSetup;
    use crate::battle::BattleSetup;
    use crate::tested_discs::{discs, library};
    use crate::tested_graphics::painter;

    #[test]
    fn the_game_rests_under_the_editors_that_do_not_show_it() {
        for disc in discs() {
            let library = library(&disc).expect("the content");
            let title: DefinitionId = "title".parse().expect("a name");
            let setup = SessionSetup {
                battle: BattleSetup::first(&library).expect("a battle"),
                first: FirstActivity::screen(title.clone()),
                saved: SavedSlots::default(),
                save_files: None,
                seed: 1,
                threads: UnitThreads::One,
                window: PictureDefinition::ORIGINAL_SHAPE,
                shared: None,
                library: Arc::new(library),
            };
            let models = painter().expect("a graphics card").scenes.models().clone();
            let session = GameSession::new(setup, models).expect("a game");
            let mut playing = Playing::new(session, title.clone(), None, Instant::now()).expect("the sounds");
            let rests = |playing: &mut Playing, tab| {
                playing.workshop = Some(Workshop::on(tab));
                playing.follow_editors();
                playing.is_resting
            };
            assert_eq!(
                EditorTab::ALL.map(|(tab, _)| (tab, rests(&mut playing, tab))),
                EditorTab::ALL.map(|(tab, _)| (tab, tab != EditorTab::Screens)),
            );
            let scripts = playing.session.edited().clone();
            playing.session.try_scripts(scripts, title).expect("a trial");
            assert!(rests(&mut playing, EditorTab::Scripts));
            playing.session.settle().expect("a trial");
            assert!(!rests(&mut playing, EditorTab::Scripts));
            playing.session.end_trial();
            assert!(rests(&mut playing, EditorTab::Scripts));
            playing.rest();
            playing.close_editors(BTreeSet::new());
            assert!(!playing.is_resting);
        }
    }
}
