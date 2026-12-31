use std::sync::Arc;

use capsule_content::asset::ChangedFiles;
use capsule_content::definition::PictureDefinition;
use capsule_content::definition::audio::SoundName;
use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::enlargement::EnlargingNetwork;
use capsule_model::scene::{Framing, ScreenPart};
use capsule_render::model::ModelStore;
use capsule_render::renderer::DrawTarget;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::{RumbleOrder, ScreenPorts};
use capsule_screen::network::NetworkOrder;
use capsule_screen::player::{
    EditedScripts, PrintedLine, PrintedLines, ScreenClock, ScreenOpening, ScreenPlayer, ScreenRequest,
};
use capsule_screen::saved::{SaveNumber, SaveSlot, SavedSlots};
use glam::Vec2;
use rhai::{Dynamic, Map};
use tracing::warn;
use wgpu::CommandEncoder;

use super::current_activity::Activity;
use super::kept_activity::KeptActivity;
use super::loading::{ActivityLoader, ActivityOrder, PendingActivity, told};
use super::session_digest::SessionDigest;
use super::trial_start::TrialStart;
use super::waiting_activity::WaitingActivity;
use super::{
    ActivityError, ContentChange, FirstActivity, SaveKeeper, SessionPast, SessionSetup, SharedGame,
    SharedStart,
};
use crate::audio::{HeardVoice, SoundRequest};
use crate::background::Stopped;
use crate::battle::{BattleOrder, BattleSetup, BattleView, BattleViewError, TickInputs};
use crate::drawing::PicturePainter;
use crate::input::ControlPorts;
use crate::screen::ScreenView;
use crate::settings::SaveFiles;

mod late_arrivals;

/// Screen over the battles chosen without any other one.
const CHOSEN_BATTLE: &str = "chosen_battle";
/// Table of the music of the battles without any of their own.
const BATTLE_MUSICS: &str = "battle_musics";
/// Field of its rows: the number of the music, or its identifier.
const MUSIC: &str = "music";

/// What becomes of what is on the screen once something else is ready.
#[derive(Debug)]
enum Arrival {
    /// It is over.
    Next,
    /// It waits for the end of what comes.
    Visit,
    /// The player comes back to it once the editor closes, unless the editor already showed it.
    ///
    /// What comes has its own copy of the saves.
    Shown(SavedSlots),
    /// It is over, and so is everything that waits, with their sounds.
    ///
    /// The battle is remembered when the player has chosen one.
    Chosen(Option<BattleSetup>),
}

/// Something the game goes to.
#[derive(Debug)]
struct AskedActivity {
    order: ActivityOrder,
    arrival: Arrival,
    /// What replaces the scripts and what the player keeps, when scripts are tried.
    trial: Option<TrialScripts>,
}

/// What a trial begins with.
#[derive(Debug)]
struct TrialScripts {
    edited: Arc<EditedScripts>,
    saved: SavedSlots,
}

/// The game from its first screen to its end.
#[derive(Debug)]
pub struct GameSession {
    library: Arc<ContentLibrary>,
    loader: ActivityLoader,
    setup: BattleSetup,
    /// The music of the last battle chosen, which no screen has asked for.
    battle_music: Option<SoundName>,
    activity: Activity,
    /// How what is there was asked for.
    order: ActivityOrder,
    /// What is being loaded, during which nothing goes on.
    loading: Option<(PendingActivity, AskedActivity)>,
    /// What could not be loaded the last time.
    refused: Option<AskedActivity>,
    /// What goes on once the screen it has asked for closes, the last one first.
    waiting: Vec<WaitingActivity>,
    /// What the player was doing, while the editor shows something else.
    aside: Option<KeptActivity>,
    /// The scripts that replace those of the content.
    edited: Arc<EditedScripts>,
    /// What the game goes back to, while other scripts are tried.
    trial: Option<TrialStart>,
    /// What the scripts write for whoever makes them.
    printed: PrintedLines,
    saved: SavedSlots,
    /// How long the screens have run.
    clock: ScreenClock,
    save_files: Option<SaveFiles>,
    /// What changes when other computers play the same game, or nothing when none does.
    shared: Option<SharedGame>,
    /// Where those who come late go on from, since the last time it was asked for.
    past: Option<Box<SessionPast>>,
    /// The music that a screen has asked for, whatever the player hears instead.
    music: Option<SoundName>,
    seed: u64,
    /// Width and height of the shape of the picture.
    shape: [u32; 2],
    /// Other mods and additions a screen has asked for since the last time they were read.
    content_change: Option<ContentChange>,
    is_over: bool,
    /// What is to be heard since the last time it was asked for.
    sounds: Vec<SoundRequest>,
    /// What the controllers are asked to do since the last time it was asked for.
    rumbles: Vec<RumbleOrder>,
}

impl GameSession {
    /// Starts the game, its models being given to a store.
    ///
    /// # Errors
    /// Fails when the first screen or the first battle cannot be used.
    pub fn new(setup: SessionSetup, store: ModelStore) -> Result<Self, ActivityError> {
        let library = setup.library;
        let store = match &library.picture.enlargement {
            Some(network) => {
                let network: EnlargingNetwork = library
                    .assets
                    .decode(network)
                    .map_err(ActivityError::UnreadableNetwork)?;
                store.enlarging(&network)?
            }
            None => store,
        };
        let loader = ActivityLoader::new(Arc::clone(&library), store, setup.threads);
        let mut battle_music = None;
        let mut music = None;
        let mut clock = ScreenClock::default();
        let printed = PrintedLines::default();
        let shape = library.picture.shape_in(setup.window);
        let prizes = prizes_of(&library, setup.shared.as_ref());
        let first = match setup.first {
            FirstActivity::Screen { screen, arguments } => ActivityOrder::screen(ScreenOpening {
                arguments,
                saved: setup.saved.clone(),
                clock: clock.clone(),
                spread: framing(shape).spread,
                printed: printed.clone(),
                prizes,
                names: setup
                    .shared
                    .as_ref()
                    .map(|shared| shared.names.clone())
                    .unwrap_or_default(),
                ..ScreenOpening::new(screen, setup.seed)
            }),
            FirstActivity::Battle { is_bare } => {
                battle_music = chosen_music(&library, setup.seed);
                let overlay = ScreenOpening {
                    saved: setup.saved.clone(),
                    clock: clock.clone(),
                    printed: printed.clone(),
                    prizes,
                    ..ScreenOpening::new(chosen_screen()?, setup.seed)
                };
                let overlay = (!is_bare).then_some(overlay);
                chosen_battle(&library, &setup.battle, setup.seed, overlay)?
            }
            FirstActivity::Past(past) => {
                let opening = past.opening();
                clock = opening.clock.clone();
                let shape = shape_on(&library, setup.shared.as_ref(), Some(&opening.screen), shape);
                let opening = ScreenOpening {
                    spread: framing(shape).spread,
                    printed: printed.clone(),
                    prizes,
                    ..opening
                };
                music.clone_from(&past.music);
                match past.battle {
                    Some(plan) => battle_under(&setup.battle, setup.shared.as_ref(), *plan, opening),
                    None => ActivityOrder::screen(opening),
                }
            }
        };
        let sounds = battle_music.iter().chain(&music);
        let sounds = sounds.cloned().map(music_request).collect();
        Ok(Self {
            activity: loader.load(first.clone())?,
            battle_music,
            order: first,
            library,
            loader,
            loading: None,
            refused: None,
            setup: setup.battle,
            waiting: Vec::new(),
            aside: None,
            edited: Arc::default(),
            trial: None,
            printed,
            saved: setup.saved,
            clock,
            save_files: setup.save_files,
            shared: setup.shared,
            past: None,
            music,
            seed: setup.seed,
            shape,
            content_change: None,
            is_over: false,
            sounds,
            rumbles: Vec::new(),
        })
    }

    /// What another game starts with to go with another content, without changing anything the player keeps.
    pub fn apart(
        &self,
        library: Arc<ContentLibrary>,
        first: FirstActivity,
        window: [u32; 2],
    ) -> SessionSetup {
        SessionSetup {
            library,
            battle: self.setup.clone(),
            first,
            saved: self.kept_saves().apart(),
            save_files: None,
            seed: self.seed,
            threads: self.loader.threads(),
            window,
            shared: None,
        }
    }

    /// What a game that other computers play too starts with, which writes nothing by itself.
    ///
    /// # Errors
    /// Fails when the content lacks something a battle needs.
    pub fn shared(&self, start: SharedStart, window: [u32; 2]) -> Result<SessionSetup, BattleViewError> {
        Ok(SessionSetup {
            library: Arc::clone(&self.library),
            // What the player has chosen in the menu is not known by the others.
            battle: BattleSetup::first(&self.library)?,
            first: start.first,
            saved: start.saved,
            save_files: None,
            seed: start.seed,
            threads: self.loader.threads(),
            window,
            shared: Some(start.game),
        })
    }

    /// What brings some parts of the save of a shared game back to the one of the player.
    pub fn keeper(&self, parts: Vec<String>) -> SaveKeeper {
        SaveKeeper::new(self.kept_saves().clone(), self.save_files.clone(), parts)
    }

    /// What the player keeps, whatever is there.
    pub fn own_saves(&self) -> &SavedSlots {
        self.kept_saves()
    }

    /// What brings the player back where they are, or nothing when it needs what came before.
    pub fn place(&self) -> Option<FirstActivity> {
        let (order, waiting) = self
            .kept()
            .map_or((&self.order, &self.waiting), |kept| (&kept.order, &kept.waiting));
        match order {
            ActivityOrder::Screen {
                opening,
                follows_battle: false,
            } if waiting.is_empty() => Some(FirstActivity::Screen {
                screen: opening.screen.clone(),
                arguments: self
                    .played_screen()
                    .and_then(ScreenView::stay)
                    .unwrap_or_else(|| opening.arguments.clone()),
            }),
            _ => None,
        }
    }

    /// What brings back the screen that is shown instead of what the player does, if there is one.
    pub fn shown(&self) -> Option<(DefinitionId, Map)> {
        self.aside.as_ref()?;
        let start = self.trial.as_ref();
        match start.map_or(&self.order, |start| &start.kept.order) {
            ActivityOrder::Screen { opening, .. } => {
                Some((opening.screen.clone(), opening.arguments.clone()))
            }
            ActivityOrder::Battle { .. } => None,
        }
    }

    /// What the player does, while something else is there.
    fn kept(&self) -> Option<&KeptActivity> {
        let start = || self.trial.as_ref().map(|start| &start.kept);
        self.aside.as_ref().or_else(start)
    }

    /// What the player keeps, whatever is there.
    fn kept_saves(&self) -> &SavedSlots {
        self.kept().map_or(&self.saved, |kept| &kept.saved)
    }

    /// What everybody has brought to the game.
    #[cfg(test)]
    pub const fn brought(&self) -> &SavedSlots {
        &self.saved
    }

    /// The screen that answers the buttons, if there is one.
    pub fn screen(&self) -> Option<&ScreenView> {
        self.activity.screen()
    }

    /// The screen that answers the buttons, if there is one, to change what it shows.
    pub fn screen_mut(&mut self) -> Option<&mut ScreenView> {
        self.activity.screen_mut()
    }

    /// Which save of the player is played with, whatever the one that the editors choose.
    pub fn save_number(&self) -> SaveNumber {
        self.kept_saves().player.number()
    }

    /// Everything the game knows.
    pub const fn library(&self) -> &Arc<ContentLibrary> {
        &self.library
    }

    /// The last battle chosen.
    pub const fn setup(&self) -> &BattleSetup {
        &self.setup
    }

    /// The battle, if there is one.
    pub fn battle(&self) -> Option<&BattleView> {
        match &self.activity {
            Activity::Screen(_) => None,
            Activity::Battle { view, .. } => Some(view),
        }
    }

    /// Whether the player fights the battle chosen in the menu.
    pub fn is_chosen_battle(&self) -> bool {
        match &self.activity {
            Activity::Battle { overlay, .. } => overlay
                .as_ref()
                .is_none_or(|overlay| overlay.id().as_str() == CHOSEN_BATTLE),
            Activity::Screen(_) => false,
        }
    }

    /// What the luck of the next activity comes from.
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Whether a screen has asked to leave the game.
    pub const fn is_over(&self) -> bool {
        self.is_over
    }

    /// Takes the mods and the additions a screen has asked for since the last call.
    pub const fn take_content_change(&mut self) -> Option<ContentChange> {
        self.content_change.take()
    }

    /// Tells the width and the height of the window, in pixels.
    pub fn fit_window(&mut self, window: [u32; 2]) {
        self.shape = self.library.picture.shape_in(window);
    }

    /// Width and height of the shape of the picture.
    pub fn shape(&self) -> [u32; 2] {
        self.shape_on(self.activity.screen().map(ScreenView::id))
    }

    /// Width and height of the shape of the picture on a screen.
    fn shape_on(&self, screen: Option<&DefinitionId>) -> [u32; 2] {
        shape_on(&self.library, self.shared.as_ref(), screen, self.shape)
    }

    /// Width and height of what the picture shows, 1 being those of what the original shows.
    pub fn spread(&self) -> Vec2 {
        framing(self.shape()).spread
    }

    /// Ticks in a second.
    pub fn tick_rate(&self) -> u32 {
        self.battle()
            .map_or(ScreenPlayer::TICK_RATE, BattleView::tick_rate)
    }

    /// Loads a screen that comes instead of everything that is there, which stays there until then.
    ///
    /// # Errors
    /// Fails when nothing can be loaded.
    pub fn open(&mut self, screen: DefinitionId) -> Result<(), ActivityError> {
        let opening = self.chosen_opening(screen);
        self.load(ActivityOrder::screen(opening), Arrival::Chosen(None))
    }

    /// Loads a screen that is given something and that is shown instead of what the player does, which is left as it is.
    ///
    /// It has its own copy of the saves, and nothing it does is written.
    ///
    /// # Errors
    /// Fails when nothing can be loaded.
    pub fn show(&mut self, screen: DefinitionId, arguments: Map) -> Result<(), ActivityError> {
        self.end_trial();
        let saved = self.kept_saves().apart();
        let opening = ScreenOpening {
            arguments,
            saved: saved.clone(),
            can_close: true,
            ..self.opening(screen)
        };
        self.load(ActivityOrder::screen(opening), Arrival::Shown(saved))
    }

    /// Goes back to what the player was doing before something else was shown, and tells whether anything was.
    pub fn go_back(&mut self) -> bool {
        self.end_trial();
        self.loading
            .take_if(|(_, asked)| matches!(asked.arrival, Arrival::Shown(_)));
        let Some(kept) = self.aside.take() else {
            return false;
        };
        self.go_back_to(kept);
        true
    }

    /// Shows the models of files that have changed as they are now, in everything that is there or that waits.
    ///
    /// # Errors
    /// Fails when one of the files cannot be used, or when what was being loaded cannot.
    pub fn renew_models(&mut self, changed: &ChangedFiles) -> Result<(), ActivityError> {
        self.settle()?;
        let waiting = self.waiting.iter_mut().map(|waiting| &mut waiting.activity);
        let trial = self.trial.iter_mut().map(|start| &mut start.kept);
        let kept = self.aside.iter_mut().chain(trial);
        let kept = kept.flat_map(KeptActivity::activities_mut);
        let activities = std::iter::once(&mut self.activity).chain(waiting).chain(kept);
        self.loader.renew(changed, activities)
    }

    /// Whether something is being loaded, during which nothing goes on.
    pub const fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Goes on with what has been loaded, and tells whether nothing is being loaded any more.
    ///
    /// # Errors
    /// Fails when what was asked for cannot be used, what is there being able to go on.
    pub fn arrive(&mut self) -> Result<bool, ActivityError> {
        let loaded = match &self.loading {
            None => return Ok(true),
            Some((pending, _)) => pending.poll(),
        };
        let Some(loaded) = loaded else {
            return Ok(false);
        };
        if let Some((_, asked)) = self.loading.take() {
            self.receive(loaded, asked)?;
        }
        Ok(true)
    }

    /// Waits for what is being loaded.
    ///
    /// # Errors
    /// Fails when it cannot be used, what is there being able to go on.
    pub fn settle(&mut self) -> Result<(), ActivityError> {
        match self.loading.take() {
            Some((pending, asked)) => self.receive(pending.wait(), asked),
            None => Ok(()),
        }
    }

    fn load(&mut self, order: ActivityOrder, arrival: Arrival) -> Result<(), ActivityError> {
        self.ask(AskedActivity {
            order,
            arrival,
            trial: None,
        })
    }

    fn ask(&mut self, asked: AskedActivity) -> Result<(), ActivityError> {
        self.refused = None;
        self.loading = Some((self.loader.start(asked.order.clone())?, asked));
        self.rumbles.push(RumbleOrder::Stop);
        Ok(())
    }

    fn receive(
        &mut self,
        loaded: Result<Result<Activity, ActivityError>, Stopped>,
        asked: AskedActivity,
    ) -> Result<(), ActivityError> {
        let activity = match loaded.map_err(ActivityError::LoaderStopped).flatten() {
            Ok(activity) => activity,
            Err(failure) => {
                self.refused = Some(asked);
                return Err(failure);
            }
        };
        let AskedActivity {
            order,
            arrival,
            trial,
        } = asked;
        let activity = std::mem::replace(&mut self.activity, activity);
        let order = std::mem::replace(&mut self.order, order);
        if let Some(TrialScripts { edited, saved }) = trial {
            self.silence();
            let edited = std::mem::replace(&mut self.edited, edited);
            if self.trial.is_none() {
                self.trial = Some(TrialStart {
                    kept: self.keep(activity, order, saved),
                    edited,
                });
                return Ok(());
            }
            self.saved = saved;
        }
        match arrival {
            Arrival::Next => {}
            Arrival::Visit => self.waiting.push(WaitingActivity { activity, order }),
            Arrival::Shown(saved) => {
                self.silence();
                if self.aside.is_none() {
                    self.aside = Some(self.keep(activity, order, saved));
                } else {
                    self.waiting.clear();
                    self.saved = saved;
                }
            }
            Arrival::Chosen(setup) => {
                self.waiting.clear();
                if let Some(kept) = self.aside.take() {
                    self.saved = kept.saved;
                }
                self.silence();
                self.battle_music = None;
                if let Some(setup) = setup {
                    self.battle_music = chosen_music(&self.library, self.seed);
                    self.sounds.extend(self.battle_music.clone().map(music_request));
                    self.setup = setup;
                }
            }
        }
        Ok(())
    }

    /// Puts aside what the player was doing, for something that has its own copy of the saves.
    fn keep(&mut self, activity: Activity, order: ActivityOrder, saved: SavedSlots) -> KeptActivity {
        KeptActivity {
            activity,
            order,
            waiting: std::mem::take(&mut self.waiting),
            saved: std::mem::replace(&mut self.saved, saved),
        }
    }

    /// Goes on with what had been put aside, whatever is there or comes.
    fn go_back_to(&mut self, kept: KeptActivity) {
        let KeptActivity {
            activity,
            order,
            waiting,
            saved,
        } = kept;
        (self.activity, self.order) = (activity, order);
        (self.waiting, self.saved) = (waiting, saved);
        (self.loading, self.refused) = (None, None);
        self.silence();
        self.rumbles.push(RumbleOrder::Stop);
        if let Some(screen) = self.activity.screen_mut() {
            screen.resume(ScreenPorts::default());
        }
        let music = self.screen().and_then(ScreenView::music);
        let music = music.map(|music| music.request(None));
        let battle_music = || self.battle_music.clone().map(music_request);
        let music = music.or_else(battle_music);
        self.sounds.extend(music);
    }

    /// Ends everything that is heard.
    fn silence(&mut self) {
        let silence = [SoundOrder::Hush, SoundOrder::Silence(0), SoundOrder::Unhush];
        self.sounds.extend(silence.map(SoundRequest::from));
    }

    /// The scripts that replace those of the content outside the trial.
    pub fn edited(&self) -> &EditedScripts {
        self.trial.as_ref().map_or(&self.edited, |start| &start.edited)
    }

    /// Replaces the scripts of the content in the screens that open from now on, those that are tried going away with the trial.
    pub fn edit(&mut self, scripts: EditedScripts) {
        let edited = self
            .trial
            .as_mut()
            .map_or(&mut self.edited, |start| &mut start.edited);
        *edited = Arc::new(scripts);
    }

    /// Whether what is there is a trial of other scripts.
    pub const fn is_on_trial(&self) -> bool {
        self.trial.is_some()
    }

    /// Whether the player tries other scripts, or is about to.
    pub fn is_trying(&self) -> bool {
        let is_coming = |(_, asked): &(PendingActivity, AskedActivity)| asked.trial.is_some();
        self.trial.is_some() || self.loading.as_ref().is_some_and(is_coming)
    }

    /// Starts a screen with other scripts until the trial ends, as it was started the last time if it is one of the last ones.
    ///
    /// Nothing the player keeps is changed.
    ///
    /// # Errors
    /// Fails when nothing can be loaded, or when what was being loaded before the trial cannot be used.
    pub fn try_scripts(&mut self, scripts: EditedScripts, screen: DefinitionId) -> Result<(), ActivityError> {
        let is_trying = self.is_trying();
        if !is_trying {
            self.settle()?;
        }
        let is_wanted = |order: &ActivityOrder| {
            let opening = order.opening();
            opening.is_some_and(|opening| opening.screen == screen)
        };
        // What was coming during the trial is asked for again, whatever became of it.
        let coming = self.loading.take().map(|(_, asked)| asked);
        let coming = coming.or(self.refused.take()).filter(|_| is_trying);
        let coming = coming.filter(|asked| is_wanted(&asked.order));
        let start = self.trial.as_ref().map(|start| &start.kept.order);
        let known = Some(&self.order).filter(|order| is_wanted(order));
        let known = known.or(start.filter(|order| is_wanted(order))).cloned();
        let (mut order, arrival) = match (coming, known) {
            (Some(asked), _) => (asked.order, asked.arrival),
            (None, Some(order)) => (order, Arrival::Next),
            (None, None) => (ActivityOrder::screen(self.opening(screen)), Arrival::Next),
        };
        let start = self.trial.as_ref();
        let kept = start.map_or(&self.saved, |start| &start.kept.saved);
        let trial = TrialScripts {
            edited: Arc::new(scripts),
            saved: kept.apart(),
        };
        if let Some(opening) = order.opening_mut() {
            opening.saved = trial.saved.clone();
            opening.edited = Arc::clone(&trial.edited);
        }
        self.ask(AskedActivity {
            order,
            arrival,
            trial: Some(trial),
        })
    }

    /// Goes back to where the game was before other scripts were tried.
    pub fn end_trial(&mut self) {
        self.loading.take_if(|(_, asked)| asked.trial.is_some());
        let Some(start) = self.trial.take() else {
            return;
        };
        self.edited = start.edited;
        self.go_back_to(start.kept);
    }

    /// Takes what the scripts have written for whoever makes them since the last call.
    pub fn take_printed(&self) -> Vec<PrintedLine> {
        self.printed.take()
    }

    /// Takes what is to be heard since the last call.
    pub fn take_sounds(&mut self) -> Vec<SoundRequest> {
        std::mem::take(&mut self.sounds)
    }

    /// Takes what the controllers are asked to do since the last call.
    pub fn take_rumbles(&mut self) -> Vec<RumbleOrder> {
        std::mem::take(&mut self.rumbles)
    }

    /// Tells the battle and the screen, if there is one, what is being said.
    ///
    /// # Errors
    /// Fails when a script cannot read it.
    pub fn tell_voices(&mut self, voices: &[HeardVoice]) -> Result<(), ActivityError> {
        if let Activity::Battle { view, .. } = &mut self.activity {
            view.set_spoken(voices.iter().any(|voice| voice.shows_face));
        }
        if let Some(screen) = self.activity.screen() {
            let voices = rhai::serde::to_dynamic(voices).map_err(ActivityError::Report)?;
            screen.tell_voices(voices);
        }
        Ok(())
    }

    /// The screen the player is on, unless the editors show or try something else.
    pub fn played_screen(&self) -> Option<&ScreenView> {
        self.activity.screen().filter(|_| self.is_played())
    }

    /// Tells the screen what is known of the player online, unless something else is shown.
    pub fn tell_network(&self, network: Dynamic) {
        if let Some(screen) = self.played_screen() {
            screen.tell_network(network);
        }
    }

    /// Takes what the screen has asked for the player to be online since the last call.
    ///
    /// Nothing that the editors show asks anything.
    pub fn take_network_orders(&self) -> Vec<NetworkOrder> {
        let screen = self.activity.screen();
        let orders = screen.map(ScreenView::take_network_orders).unwrap_or_default();
        if self.is_played() { orders } else { Vec::new() }
    }

    /// Whether what is there is what the player does, and not what the editors show or try.
    fn is_played(&self) -> bool {
        !self.is_trying() && self.aside.is_none()
    }

    /// Sums up everything that the next ticks come from, for the computers that play the same game to compare.
    pub fn digest(&self) -> u64 {
        let mut digest = SessionDigest::default();
        digest.number(self.seed);
        digest.number(self.clock.ticks().into());
        let waiting = self.waiting.iter().map(|waiting| &waiting.order);
        let openings = waiting.chain([&self.order]).filter_map(ActivityOrder::opening);
        for opening in openings {
            digest.name(opening.screen.as_str());
            digest.map(&opening.arguments);
        }
        if let Some(screen) = self.activity.screen() {
            digest.number(screen.luck());
            digest.part(&screen.voices());
        }
        if let Some(view) = self.battle() {
            digest.number(view.battle().digest());
        }
        digest.finish()
    }

    /// Opens a screen with nothing to tell it.
    fn opening(&mut self, screen: DefinitionId) -> ScreenOpening {
        self.seed = self.seed.wrapping_add(1);
        let instead = self
            .shared
            .as_ref()
            .and_then(|shared| shared.instead.get(&screen));
        let screen = instead.cloned().unwrap_or(screen);
        ScreenOpening {
            saved: self.saved.clone(),
            clock: self.clock.clone(),
            spread: framing(self.shape_on(Some(&screen))).spread,
            edited: Arc::clone(&self.edited),
            printed: self.printed.clone(),
            can_close: !self.waiting.is_empty() || self.aside.is_some(),
            prizes: prizes_of(&self.library, self.shared.as_ref()),
            names: self.names(),
            ..ScreenOpening::new(screen, self.seed)
        }
    }

    /// Opens a screen that comes instead of everything that is there, with what the player keeps.
    fn chosen_opening(&mut self, screen: DefinitionId) -> ScreenOpening {
        ScreenOpening {
            saved: self.kept_saves().clone(),
            can_close: false,
            ..self.opening(screen)
        }
    }

    /// Loads a battle the player has chosen, what is there staying there until then.
    ///
    /// # Errors
    /// Fails when the rules of the battle do not exist, or when nothing can be loaded.
    pub fn fight(&mut self, setup: BattleSetup) -> Result<(), ActivityError> {
        let overlay = self.chosen_opening(chosen_screen()?);
        let order = chosen_battle(&self.library, &setup, self.seed, Some(overlay))?;
        self.load(order, Arrival::Chosen(Some(setup)))
    }

    /// What the players give for the next tick, once what is being loaded is there.
    ///
    /// # Errors
    /// Fails when what is being loaded cannot be used.
    pub fn inputs(&mut self, controls: &ControlPorts) -> Result<TickInputs, ActivityError> {
        self.settle()?;
        let without_view = || TickInputs {
            controls: *controls,
            ..TickInputs::default()
        };
        Ok(self
            .battle()
            .map_or_else(without_view, |view| view.inputs(controls)))
    }

    /// Runs one tick, once what is being loaded is there.
    ///
    /// The same inputs always make the same game from the same start.
    ///
    /// # Errors
    /// Fails when a script fails, or when the next screen cannot be used.
    pub fn advance(&mut self, inputs: &TickInputs) -> Result<(), ActivityError> {
        self.settle()?;
        let framing = framing(self.shape());
        if let Activity::Battle { view, .. } = &mut self.activity {
            view.fit(framing);
        }
        if let Some(screen) = self.activity.screen() {
            screen.fit(framing.spread);
        }
        let (screen, view) = match &mut self.activity {
            Activity::Battle { view, overlay: None } => {
                view.advance(inputs)?;
                self.sounds.extend(view.sounds().map(SoundRequest::Unit));
                self.rumbles.extend(view.rumbles());
                return Ok(());
            }
            Activity::Battle {
                view,
                overlay: Some(overlay),
            } => {
                let direction = overlay.battle_direction();
                view.show(direction.shot);
                if direction.runs {
                    if direction.leaves_path {
                        view.leave_paths();
                    }
                    if direction.forgets_presses {
                        view.forget_presses();
                    }
                    view.set_played(direction.is_played);
                    view.advance(inputs)?;
                    let sounds = view.sounds().filter(|_| direction.is_heard);
                    self.sounds.extend(sounds.map(SoundRequest::Unit));
                    self.sounds
                        .push(SoundRequest::HoldMusic(view.battle().time_is_stopped()));
                    self.rumbles.extend(view.rumbles());
                } else {
                    view.rest();
                    self.rumbles.push(RumbleOrder::Stop);
                }
                overlay.tell_battle(told(view)?);
                (overlay, Some(view))
            }
            Activity::Screen(screen) => (screen, None),
        };
        let held = inputs.controls.screen_ports();
        let request = screen.advance(held)?;
        let orders = screen.take_sounds();
        self.music = asked_music(&orders, self.music.take());
        self.sounds
            .extend(orders.into_iter().filter_map(|order| match order {
                SoundOrder::Speech {
                    unit,
                    occasion,
                    variant,
                } => {
                    let speech = view.as_ref()?.speech(unit, occasion, variant)?;
                    Some(SoundRequest::Speech(speech))
                }
                order => Some(screen.request(order)),
            }));
        self.sounds
            .extend(screen.take_film_sound().map(SoundRequest::Film));
        self.rumbles.extend(screen.take_rumbles());
        for slot in screen.take_saves() {
            self.save(slot);
        }
        // Nothing that the editors show ends the game, nor what is not written.
        let is_trying = self.is_trying();
        let is_played = self.is_played();
        let is_shared = self.shared.is_some();
        let request = request.filter(|request| match request {
            ScreenRequest::Quit => is_played,
            // The others would not have the same content any more.
            ScreenRequest::Reload { .. } => is_played && !is_shared,
            _ => true,
        });
        match request {
            Some(ScreenRequest::Open { screen, arguments }) => {
                let opening = ScreenOpening {
                    arguments,
                    held,
                    ..self.opening(screen)
                };
                self.tell_past(&opening, None);
                let order = ActivityOrder::Screen {
                    opening: Box::new(opening),
                    follows_battle: self.battle().is_some(),
                };
                self.load(order, Arrival::Next)?;
            }
            Some(ScreenRequest::Visit { screen, arguments }) => {
                let opening = ScreenOpening {
                    arguments,
                    held,
                    can_close: true,
                    ..self.opening(screen)
                };
                self.load(ActivityOrder::screen(opening), Arrival::Visit)?;
            }
            Some(ScreenRequest::Close) => match self.waiting.pop() {
                Some(waiting) => {
                    (self.activity, self.order) = (waiting.activity, waiting.order);
                    if let Some(screen) = self.activity.screen_mut() {
                        screen.resume(held);
                    }
                }
                None if is_trying => self.end_trial(),
                None if self.go_back() => {}
                None => return Err(ActivityError::NothingWaits),
            },
            Some(ScreenRequest::Fight {
                plan,
                screen,
                arguments,
            }) => {
                let opening = ScreenOpening {
                    arguments,
                    held,
                    ..self.opening(screen)
                };
                self.tell_past(&opening, Some(&plan));
                let order = battle_under(&self.setup, self.shared.as_ref(), *plan, opening);
                self.load(order, Arrival::Next)?;
            }
            Some(ScreenRequest::Reload {
                choices,
                screen,
                arguments,
            }) => {
                let first = FirstActivity::Screen { screen, arguments };
                self.content_change = Some(ContentChange { choices, first });
            }
            Some(ScreenRequest::Quit) => self.is_over = true,
            None => {}
        }
        Ok(())
    }

    /// Writes one of the saves, unless something else than what the player does is there.
    fn save(&self, slot: SaveSlot) {
        if !self.is_played() {
            return;
        }
        let keeper = self.shared.as_ref().and_then(|shared| shared.keeper.as_ref());
        let outcome = match (keeper.filter(|_| slot == SaveSlot::Player), &self.save_files) {
            (Some(keeper), _) => keeper.keep(&self.saved),
            (None, Some(files)) => files.write(&self.saved, slot),
            (None, None) => Ok(()),
        };
        if let Err(error) = outcome {
            let error = anyhow::Error::from(error);
            warn!("the game is not saved: {error:#}");
        }
    }

    /// Waits until the pictures of the borgs that are shown are made, and shows them.
    pub fn finish_portraits(&mut self) {
        self.loader.finish_portraits(self.activity.screen_mut());
    }

    /// Waits until the pictures of the models that have been drawn are as large as they can be.
    pub fn finish_pictures(&self) {
        self.loader.finish_pictures();
    }

    /// Draws a picture between the last two ticks, `share` going from 0 to 1.
    ///
    /// The last tick is shown as it is while something is loaded, during which no other one comes.
    pub fn draw(
        &self,
        painter: &mut PicturePainter,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        share: f32,
    ) {
        painter.scenes.redraws_edges = self.library.picture.redraws_edges;
        let share = if self.is_loading() { 1.0 } else { share };
        match &self.activity {
            Activity::Screen(screen) => screen.draw(painter, encoder, target, false, share),
            Activity::Battle { view, overlay } => {
                for (position, (shown, part)) in view.parts().into_iter().enumerate() {
                    let Some(camera) = view.camera(shown, share) else {
                        continue;
                    };
                    let mut scene = view.scene(shown, camera, share);
                    // The first view clears the whole picture for all of them.
                    scene.background = scene.background.filter(|_| position == 0);
                    painter
                        .scenes
                        .draw(&painter.graphics, encoder, target.within(part), &scene);
                }
                if let Some(overlay) = overlay {
                    overlay.draw(painter, encoder, target, true, share);
                }
            }
        }
    }
}

/// How a whole picture of some shape is framed.
fn framing([width, height]: [u32; 2]) -> Framing {
    Framing::new(ScreenPart::WHOLE, width as f32 / height as f32)
}

/// Width and height of the shape of the picture on a screen, which every computer has in common where the choices of the player go with it.
fn shape_on(
    library: &ContentLibrary,
    shared: Option<&SharedGame>,
    screen: Option<&DefinitionId>,
    own: [u32; 2],
) -> [u32; 2] {
    let screen = screen.and_then(|screen| library.screens.get(screen));
    let is_common = shared.is_some() && screen.is_some_and(|screen| screen.chooses_by_shape);
    if is_common {
        PictureDefinition::ORIGINAL_SHAPE
    } else {
        own
    }
}

/// The battle of a screen, with another screen over it.
fn battle_under(
    setup: &BattleSetup,
    shared: Option<&SharedGame>,
    plan: BattlePlan,
    overlay: ScreenOpening,
) -> ActivityOrder {
    let order = BattleOrder {
        plan,
        rules: setup.rules.clone(),
        camera: setup.camera.clone(),
        mind: setup.mind.clone(),
        is_watched: setup.is_watched,
        seed: overlay.seed,
        own_port: shared.map(|shared| shared.port),
    };
    ActivityOrder::Battle {
        order: Box::new(order),
        overlay: Some(Box::new(overlay)),
    }
}

/// The music that is heard once some orders are obeyed, `music` being the one that was before.
fn asked_music(orders: &[SoundOrder], music: Option<SoundName>) -> Option<SoundName> {
    let asked = orders.iter().rev().find_map(|order| match order {
        SoundOrder::Music(name) | SoundOrder::ChangeMusic { music: name, .. } => Some(Some(name.clone())),
        SoundOrder::Silence(_) => Some(None),
        _ => None,
    });
    asked.unwrap_or(music)
}

/// The borgs that the player receives for having won them online.
///
/// Those who play together already have what each of them has received, and must not receive what the others have.
fn prizes_of(library: &ContentLibrary, shared: Option<&SharedGame>) -> Vec<DefinitionId> {
    match shared {
        None => library.added_borgs().cloned().collect(),
        Some(_) => Vec::new(),
    }
}

/// The screen over the battle the player has chosen in the menu.
fn chosen_screen() -> Result<DefinitionId, ActivityError> {
    CHOSEN_BATTLE.parse().map_err(ActivityError::ChosenScreen)
}

/// The battle the player has chosen in the menu, with a screen over it or without any.
fn chosen_battle(
    library: &ContentLibrary,
    setup: &BattleSetup,
    seed: u64,
    overlay: Option<ScreenOpening>,
) -> Result<ActivityOrder, ActivityError> {
    let rules = library.rules.get(&setup.rules);
    let rules = rules.ok_or_else(|| ActivityError::UnknownRules {
        rules: setup.rules.clone(),
    })?;
    Ok(ActivityOrder::Battle {
        order: Box::new(setup.order(rules, seed)),
        overlay: overlay.map(Box::new),
    })
}

/// The music of a battle the player has chosen in the menu.
fn chosen_music(library: &ContentLibrary, seed: u64) -> Option<SoundName> {
    let musics = &library.free_tables.get(&BATTLE_MUSICS.parse().ok()?)?.rows;
    let place = seed.checked_rem(musics.len() as u64)?;
    let music = musics.get(usize::try_from(place).ok()?)?.get(MUSIC)?;
    let number = music.as_integer().map(SoundName::Number);
    let name = || music.as_str().map(|name| SoundName::Named(name.to_owned()));
    number.or_else(name)
}

/// What starts a music.
fn music_request(music: SoundName) -> SoundRequest {
    SoundOrder::Music(music).into()
}

#[cfg(test)]
mod tests;
