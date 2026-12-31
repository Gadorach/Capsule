//! Players who share a screen, each with a controller.

use capsule_content::definition::battle::{BattlePlan, CommanderPlan};
use capsule_screen::input::{ScreenButton, ScreenButtons, ScreenPorts};
use capsule_screen::player::ScreenRequest;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::screen_run::ScreenRun;

/// Ticks of what is shown before a battle.
const OPENING_MOMENTS: usize = 240;

/// The players of a screen, whose controllers are the first ones.
pub struct LocalPlayers {
    pub run: ScreenRun,
    pub players: usize,
}

impl LocalPlayers {
    /// Opens a screen, then lets some ticks go.
    pub fn open(run: ScreenRun, players: usize, ticks: usize) -> Self {
        let mut players = Self { run, players };
        players.wait(ticks);
        players
    }

    /// Some of the players press a button for one tick, then some ticks go.
    pub fn press(&mut self, players: &[usize], button: ScreenButton, ticks: usize) {
        let ports = (0..self.players).map(|port| {
            let buttons = players.contains(&port).then_some(button);
            Some(ScreenButtons::from_iter(buttons).into())
        });
        self.run.play(1, ScreenPorts::new(ports));
        self.wait(ticks);
    }

    /// Lets some ticks go.
    pub fn wait(&mut self, ticks: usize) {
        self.run.play(ticks, resting(self.players));
    }

    /// The screen that is asked for, with its arguments.
    pub fn next_screen(&mut self) -> (String, Map) {
        match self.run.request.take() {
            Some(ScreenRequest::Open { screen, arguments }) => (screen.to_string(), arguments),
            other => panic!("another request: {other:?}"),
        }
    }

    /// The battle that starts after the screen that shows who fights, and the one that leads it with its arguments.
    pub fn fight(&mut self, shelf: &SceneShelf, opening: &str) -> (BattlePlan, String, Map) {
        let (screen, arguments) = self.next_screen();
        assert_eq!(screen, opening);
        battle_after(ScreenRun::open(shelf, &screen, &self.run.saved, arguments))
    }
}

/// The controllers of some players who press nothing.
pub fn resting(players: usize) -> ScreenPorts {
    ScreenPorts::new((0..players).map(|_| Some(ScreenButtons::default().into())))
}

/// The battle that starts after a screen that shows who fights, and the one that leads it with its arguments.
pub fn battle_after(mut opening: ScreenRun) -> (BattlePlan, String, Map) {
    opening.wait(OPENING_MOMENTS);
    match opening.request.take() {
        Some(ScreenRequest::Fight {
            plan,
            screen,
            arguments,
        }) => (*plan, screen.to_string(), arguments),
        other => panic!("another request: {other:?}"),
    }
}

/// What the borgs of a team cost, a borg of the machine costing two thirds of its energy.
pub fn cost_of(shelf: &SceneShelf, commander: &CommanderPlan) -> u32 {
    let borgs = &shelf.library().borgs;
    let costs = commander.squad.iter().map(|unit| {
        let colour = unit.colour.as_deref().expect("a colour");
        let cost = borgs[&unit.borg].energy_cost[colour];
        if commander.is_player { cost } else { cost * 2 / 3 }
    });
    costs.sum()
}

/// A saved game with three borgs in one force, whose name is `A`.
pub const FILE: &str = r#"#{
    name: "A",
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 3, borg: "pl0200", colour: "normal", level: 0, experience: 0, is_new: false },
    ],
    stored: [],
    crystals: [],
    next_number: 4,
    forces: [#{ name: "A", units: [3, 2, 1] }],
    force: 0,
}"#;
