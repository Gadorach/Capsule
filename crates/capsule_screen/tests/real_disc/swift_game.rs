//! The screens of the game one after the other, without any battle.

use std::error::Error;

use capsule_content::definition::battle::{BattlePlan, WaveAct, WaveSource, WaveUnit};
use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::{BattleGlance, RehearsedGame, SeenBorg};
use capsule_screen::input::{ScreenButton, ScreenButtons, ScreenPorts};
use capsule_screen::player::{ScreenClock, ScreenOpening, ScreenPlayer, ScreenRequest};
use capsule_screen::saved::{PlayerSaves, SavedData, SavedSlots};
use capsule_screen::shelf::SceneShelf;
use rhai::{Dynamic, Map};

/// Colour of a borg that has none of its own.
const USUAL_COLOUR: &str = "normal";

/// The way from one screen to the next, where a battle only waits to be decided.
pub struct SwiftGame<'a> {
    shelf: &'a SceneShelf,
    screen: ScreenPlayer,
    /// Screens that wait for the one that is there.
    waiting: Vec<ScreenPlayer>,
    saved: SavedSlots,
    clock: ScreenClock,
    /// The battle that waits, and the screen that would be over it.
    battle: Option<(BattlePlan, String)>,
    seed: u64,
}

impl<'a> SwiftGame<'a> {
    /// Starts on a screen.
    pub fn new(shelf: &'a SceneShelf, screen: &str, saved: SavedData, seed: u64) -> Self {
        let clock = ScreenClock::default();
        let saved = SavedSlots::from(saved);
        let opening = ScreenOpening {
            saved: saved.clone(),
            clock: clock.clone(),
            ..ScreenOpening::new(screen.parse().expect("a valid name"), seed)
        };
        Self {
            shelf,
            screen: ScreenPlayer::open(shelf, opening).unwrap_or_else(|error| panic!("{error:?}")),
            waiting: Vec::new(),
            saved,
            clock,
            battle: None,
            seed,
        }
    }

    fn opened(&mut self, screen: &str, arguments: Map) -> Result<ScreenPlayer, Box<dyn Error + Send + Sync>> {
        self.seed += 1;
        let opening = ScreenOpening {
            arguments,
            saved: self.saved.clone(),
            clock: self.clock.clone(),
            ..ScreenOpening::new(screen.parse()?, self.seed)
        };
        Ok(ScreenPlayer::open(self.shelf, opening)?)
    }
}

impl RehearsedGame for SwiftGame<'_> {
    fn library(&self) -> &ContentLibrary {
        self.shelf.library()
    }

    fn saves(&self) -> PlayerSaves {
        self.saved.player.clone()
    }

    fn screen(&self) -> String {
        match &self.battle {
            Some((_, screen)) => screen.clone(),
            None => self.screen.id().to_string(),
        }
    }

    fn memory(&self) -> &Dynamic {
        self.screen.memory()
    }

    fn battle(&self) -> Option<BattleGlance> {
        let (plan, _) = self.battle.as_ref()?;
        Some(BattleGlance {
            is_running: true,
            outcome: None,
            opponents: opponents(self.shelf.library(), plan),
            health: 0.0,
        })
    }

    fn told_battle(&self) -> String {
        String::new()
    }

    fn advance(&mut self, buttons: &[ScreenButton]) -> Result<(), Box<dyn Error + Send + Sync>> {
        let buttons = ScreenButtons::from_iter(buttons.iter().copied());
        let ports = ScreenPorts::new([Some(buttons.into()), None, None, None]);
        match self.screen.advance(ports)? {
            Some(ScreenRequest::Open { screen, arguments }) => {
                self.screen = self.opened(screen.as_str(), arguments)?;
            }
            Some(ScreenRequest::Visit { screen, arguments }) => {
                let screen = self.opened(screen.as_str(), arguments)?;
                self.waiting.push(std::mem::replace(&mut self.screen, screen));
            }
            Some(ScreenRequest::Close) => {
                self.screen = self.waiting.pop().ok_or("no screen waits")?;
            }
            Some(ScreenRequest::Fight { plan, screen, .. }) => {
                self.battle = Some((*plan, screen.to_string()));
            }
            Some(ScreenRequest::Reload {
                screen, arguments, ..
            }) => {
                self.open(screen.as_str(), arguments)?;
            }
            Some(ScreenRequest::Quit) => return Err("the game is left".into()),
            None => {}
        }
        Ok(())
    }

    fn open(&mut self, screen: &str, arguments: Map) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.battle = None;
        self.waiting.clear();
        self.screen = self.opened(screen, arguments)?;
        Ok(())
    }
}

/// Every borg the other side of a battle can have.
fn opponents(library: &ContentLibrary, plan: &BattlePlan) -> Vec<SeenBorg> {
    let teams = plan.teams.iter().skip(1);
    let squads = teams.clone().flat_map(|team| &team.commanders);
    let members = squads
        .flat_map(|commander| &commander.squad)
        .map(|member| (&member.borg, member.colour.clone()));
    let steps = teams.flat_map(|team| team.waves.iter().flatten());
    let sent = steps.filter_map(|step| match &step.act {
        WaveAct::Send(WaveUnit {
            source: WaveSource::Borg(borg),
            ..
        }) => Some((borg, None)),
        _ => None,
    });
    members
        .chain(sent)
        .map(|(borg, colour)| SeenBorg {
            borg: library.borgs[borg].form_of.as_ref().unwrap_or(borg).to_string(),
            colour: colour.unwrap_or_else(|| USUAL_COLOUR.to_owned()),
        })
        .collect()
}
