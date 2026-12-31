use std::fmt::Debug;
use std::hash::Hash;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::Modification;
use capsule_network::account::PlayerName;
use capsule_screen::input::ScreenButton;
use clap::ValueEnum;
use egui::{Align2, Button, ComboBox, DragValue, Grid, Id, RichText, ScrollArea, TextEdit, Ui, Vec2, Window};

use super::{ControlsPanel, DisplayPanel, InterfaceTexts, KeyLabels};
use crate::battle::{BattleSetup, OPPONENT_TEAM, PLAYER_TEAM, UnitChoice};
use crate::input::ControlSheet;
use crate::input::bindings::{BattleControl, BindingChange, BindingDevice, Control};
use crate::settings::DisplaySettings;

const BORG_WIDTH: f32 = 240.0;
const COLOUR_WIDTH: f32 = 110.0;
const LIST_HEIGHT: f32 = 320.0;
const TITLE_SIZE: f32 = 22.0;
const ADD: &str = "+";
const REMOVE: &str = "\u{d7}";
/// Teams, with the name of their title.
const TEAMS: [(usize, &str); 2] = [(PLAYER_TEAM, "team"), (OPPONENT_TEAM, "opponents")];

/// What the player asks the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuRequest {
    /// Go back to the game.
    Resume,
    /// Start another battle.
    Start(BattleSetup),
    /// Go to the title screen.
    Title,
    /// Go into the party of a friend.
    Join(PlayerName),
    /// Go and play the battle that the server has given to the player.
    Meet,
    /// Choose the image of another disc.
    ChooseDisc,
    /// Open the editors.
    OpenEditors,
    /// Change the keys.
    ChangeControls(BindingChange),
    /// Leave the game.
    Quit,
}

/// A part of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum MenuPage {
    /// The choice of a battle.
    #[default]
    Battle,
    /// How the game is shown, and the disc.
    Settings,
    /// The keys.
    Controls,
}

/// Pages of the menu, with the name of their title.
const PAGES: [(MenuPage, &str); 3] = [
    (MenuPage::Battle, "battle"),
    (MenuPage::Settings, "settings"),
    (MenuPage::Controls, "controls"),
];
/// Controls whose buttons are told to the player who has a gamepad in hand.
const HINTS: [Control; 2] = [
    Control::Screen(ScreenButton::Confirm),
    Control::Screen(ScreenButton::Cancel),
];

/// The menu that chooses a battle and the settings.
#[derive(Debug, Clone, Default)]
pub struct BattleMenu {
    page: MenuPage,
    controls: ControlsPanel,
    /// The battle being chosen, while the menu is open.
    draft: Option<BattleSetup>,
    search: String,
    failure: Option<String>,
}

impl BattleMenu {
    /// Whether the menu is on the screen.
    pub const fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    /// Opens the menu on the current battle, or closes it.
    pub fn toggle(&mut self, current: &BattleSetup) {
        self.failure = None;
        self.controls = ControlsPanel::default();
        self.draft = match self.draft.take() {
            Some(_) => None,
            None => Some(current.clone()),
        };
    }

    /// Shows why the request is impossible.
    pub fn report(&mut self, failure: String) {
        self.failure = Some(failure);
    }

    /// The menu when another page of it is shown.
    #[must_use]
    pub const fn on_page(mut self, page: MenuPage) -> Self {
        self.page = page;
        self
    }

    /// Whether the next key is for the menu.
    pub const fn is_waiting_for_key(&self) -> bool {
        self.is_open() && self.controls.is_waiting()
    }

    /// Draws the menu, which changes the settings of the display at once.
    pub fn show(
        &mut self,
        interface: &Ui,
        content: MenuContent,
        display: &mut DisplaySettings,
    ) -> Option<MenuRequest> {
        let draft = self.draft.as_mut()?;
        let (page, search, failure) = (&mut self.page, &mut self.search, &self.failure);
        let controls = &mut self.controls;
        let labels = KeyLabels {
            texts: content.texts,
            sheet: content.controls,
        };
        let texts = content.texts;
        Window::new("")
            .id(Id::unique("battle menu"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .resizable(false)
            .show(interface.ctx(), |ui| {
                let joined = show_invitations(ui, content);
                ui.horizontal(|ui| {
                    for (shown, title) in PAGES {
                        let title = RichText::new(texts.interface(title)).size(TITLE_SIZE);
                        ui.selectable_value(page, shown, title);
                    }
                });
                ui.separator();
                let request = match page {
                    MenuPage::Battle => {
                        show_battle(ui, draft, search, content);
                        None
                    }
                    MenuPage::Settings => show_settings(ui, display, content),
                    MenuPage::Controls => controls.show(ui, &labels).map(MenuRequest::ChangeControls),
                };
                if let Some(failure) = failure {
                    ui.colored_label(ui.visuals().error_fg_color, failure);
                }
                ui.separator();
                let buttons = ui.horizontal(|ui| {
                    let request = show_buttons(ui, *page, draft, &labels);
                    if content.is_loading {
                        ui.spinner();
                    }
                    request
                });
                request.or(joined).or(buttons.inner)
            })?
            .inner?
    }
}

/// What the menu shows.
#[derive(Debug, Clone, Copy)]
pub struct MenuContent<'a> {
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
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
    /// Whether what the player has asked is being loaded.
    pub is_loading: bool,
}

/// The battle being chosen.
fn show_battle(ui: &mut Ui, draft: &mut BattleSetup, search: &mut String, content: MenuContent) {
    let MenuContent { library, texts, .. } = content;
    ui.horizontal(|ui| {
        ui.strong(texts.interface("stage"));
        choose_stage(ui, &mut draft.stage, content);
    });
    for (team, title) in TEAMS {
        ui.separator();
        ui.strong(texts.interface(title));
        show_team(ui, draft, team, search, content);
    }
    show_modifications(ui, library, texts);
}

/// The settings, and the disc.
fn show_settings(
    ui: &mut Ui,
    display: &mut DisplaySettings,
    MenuContent {
        library,
        texts,
        samples,
        ..
    }: MenuContent,
) -> Option<MenuRequest> {
    DisplayPanel { texts, samples }.show(ui, display);
    ui.separator();
    ui.strong(texts.interface("disc_image"));
    ui.weak(library.assets.disc().image.path().display().to_string());
    let choice = ui.button(texts.interface("choose_disc"));
    choice.clicked().then_some(MenuRequest::ChooseDisc)
}

/// The friends who want the player in their party, and the battle that the server has given.
fn show_invitations(
    ui: &mut Ui,
    MenuContent {
        texts,
        invitations,
        summoned,
        ..
    }: MenuContent,
) -> Option<MenuRequest> {
    let mut joined = None;
    if let Some(name) = summoned
        && ui.button(texts.about("online_meet", name.as_str())).clicked()
    {
        joined = Some(MenuRequest::Meet);
    }
    for name in invitations {
        if ui.button(texts.about("online_join", name.as_str())).clicked() {
            joined = Some(MenuRequest::Join(name.clone()));
        }
    }
    if summoned.is_some() || !invitations.is_empty() {
        ui.separator();
    }
    joined
}

/// What leaves the menu.
fn show_buttons(ui: &mut Ui, page: MenuPage, draft: &BattleSetup, labels: &KeyLabels) -> Option<MenuRequest> {
    let texts = labels.texts;
    if page == MenuPage::Battle && ui.button(texts.interface("start")).clicked() {
        return Some(MenuRequest::Start(draft.clone()));
    }
    let menu = labels.control(Control::Battle(BattleControl::Menu));
    let resume = Button::new(texts.interface("resume")).shortcut_text(menu.unwrap_or_default());
    if ui.add(resume).clicked() {
        return Some(MenuRequest::Resume);
    }
    if ui.button(texts.interface("title")).clicked() {
        return Some(MenuRequest::Title);
    }
    if ui.button(texts.interface("editor")).clicked() {
        return Some(MenuRequest::OpenEditors);
    }
    let quit = ui.button(texts.interface("quit"));
    if matches!(labels.sheet.device, BindingDevice::Gamepad(_)) {
        for control in HINTS {
            let button = labels.control(control).unwrap_or_default();
            ui.weak(format!("{button} {}", texts.control(control.name())));
        }
    }
    quit.clicked().then_some(MenuRequest::Quit)
}

/// The borgs of a team, which the player can change, add and remove.
fn show_team(ui: &mut Ui, draft: &mut BattleSetup, team: usize, search: &mut String, content: MenuContent) {
    let mut removed = None;
    Grid::new(("team", team)).show(ui, |ui| {
        let units = draft.units.iter_mut().enumerate();
        for (index, unit) in units.filter(|(_, unit)| unit.team == team) {
            choose_borg(ui, (index, unit), search, content);
            choose_colour(ui, (index, unit), content);
            choose_level(ui, unit, content);
            // The first borg is the one the player controls.
            if index > 0 && ui.button(REMOVE).clicked() {
                removed = Some(index);
            }
            ui.end_row();
        }
    });
    if let Some(index) = removed {
        draft.units.remove(index);
    }
    if ui.button(ADD).clicked() {
        let like = draft.units.iter().rfind(|unit| unit.team == team).cloned();
        let unit = like.or_else(|| BattleSetup::new_opponent(content.library).ok());
        if let Some(unit) = unit {
            draft.add(UnitChoice { team, ..unit });
        }
    }
}

fn choose_borg(
    ui: &mut Ui,
    (index, unit): (usize, &mut UnitChoice),
    search: &mut String,
    MenuContent { library, texts, .. }: MenuContent,
) {
    let name = |id: &DefinitionId| {
        let (id, borg) = library.borgs.get_key_value(id)?;
        Some(texts.definition(&borg.name, id))
    };
    let before = unit.borg.clone();
    combo(ui, ("borg", index), (BORG_WIDTH, name(&before)), |ui| {
        ui.add(TextEdit::singleline(search).hint_text(texts.interface("search")));
        ScrollArea::vertical().max_height(LIST_HEIGHT).show(ui, |ui| {
            let wanted = search.to_lowercase();
            for (id, borg) in library.own_borgs() {
                let name = texts.definition(&borg.name, id);
                if name.to_lowercase().contains(&wanted) || id.as_str().contains(&wanted) {
                    ui.selectable_value(&mut unit.borg, id.clone(), name);
                }
            }
        });
    });
    if unit.borg != before {
        unit.colour = None;
    }
}

fn choose_colour(
    ui: &mut Ui,
    (index, unit): (usize, &mut UnitChoice),
    MenuContent { library, texts, .. }: MenuContent,
) {
    let Some(borg) = library.borgs.get(&unit.borg) else {
        return;
    };
    let current = unit.colour.as_ref().unwrap_or(&borg.default_colour).clone();
    combo(
        ui,
        ("colour", index),
        (COLOUR_WIDTH, Some(texts.colour(&current))),
        |ui| {
            for colour in borg.appearances.keys() {
                if ui
                    .selectable_label(*colour == current, texts.colour(colour))
                    .clicked()
                {
                    unit.colour = Some(colour.clone());
                }
            }
        },
    );
}

fn choose_level(ui: &mut Ui, unit: &mut UnitChoice, MenuContent { library, texts, .. }: MenuContent) {
    let Some(borg) = library.borgs.get(&unit.borg) else {
        return;
    };
    let colour = unit.colour.as_ref().unwrap_or(&borg.default_colour);
    let levels = borg.health.get(colour).map_or(1, Vec::len);
    let last = i32::try_from(levels).unwrap_or(i32::MAX).max(1);
    let mut shown = unit.level.clamp(0, last - 1) + 1;
    let prefix = format!("{} ", texts.interface("level"));
    ui.add(DragValue::new(&mut shown).range(1..=last).prefix(prefix));
    unit.level = shown - 1;
}

fn choose_stage(ui: &mut Ui, chosen: &mut DefinitionId, MenuContent { library, texts, .. }: MenuContent) {
    let name = |id: &DefinitionId| {
        let (id, stage) = library.stages.get_key_value(id)?;
        Some(texts.definition(&stage.name, id))
    };
    let current = chosen.clone();
    combo(ui, "stage", (BORG_WIDTH, name(&current)), |ui| {
        for id in library.stages.keys() {
            ui.selectable_value(chosen, id.clone(), name(id).unwrap_or_default());
        }
    });
}

fn combo(
    ui: &mut Ui,
    id: impl Hash + Debug,
    (width, current): (f32, Option<&str>),
    content: impl FnOnce(&mut Ui),
) {
    ComboBox::from_id_salt(id)
        .width(width)
        .height(LIST_HEIGHT)
        .selected_text(current.unwrap_or_default())
        .show_ui(ui, content);
}

fn show_modifications(ui: &mut Ui, library: &ContentLibrary, texts: &InterfaceTexts) {
    ui.separator();
    ui.strong(texts.interface("mods"));
    let modifications = library.modifications.loaded.iter();
    if !modifications.clone().any(Modification::is_choice) {
        ui.weak(texts.interface("no_mod"));
    }
    let languages = || library.languages.iter().map(String::as_str);
    for modification in modifications.filter(|modification| modification.is_choice()) {
        let manifest = &modification.manifest;
        ui.horizontal(|ui| {
            ui.label(manifest.name.in_languages(languages()));
            ui.weak(&manifest.version);
        })
        .response
        .on_hover_text(manifest.description.in_languages(languages()));
    }
}
