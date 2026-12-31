//! What the players do, in the menus where they meet then in the game.

use std::thread;
use std::time::{Duration, Instant};

use capsule_rehearsal::game::memory::{list, number, part, word};
use capsule_screen::input::ScreenButton;
use fastrand::Rng;
use glam::Vec2;
use rhai::Dynamic;

use super::computer::Computer;
use crate::input::ControlState;

/// Ticks between two things the player does in the menus.
const PRESS_TICKS: u32 = 4;
/// Time between two ticks of the menus, for the others to answer.
const REST: Duration = Duration::from_micros(200);
/// Longest time the players need to meet, on a computer that does much else.
const LONGEST_MEETING: Duration = Duration::from_secs(600);
/// The names of the players by their place in the party, one of which has a letter that the keyboard of the menus lacks.
pub const NAMES: [&str; 2] = ["Éric 35", "Neon"];
/// The password of every player.
pub const PASSWORD: &str = "a long password";

/// What a player does at a tick of the menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Presses a button.
    Presses(ScreenButton),
    /// Writes with the keyboard.
    Writes(String),
}

/// What a player does to play with the other one.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    /// The place in the party, whose first player starts the game.
    pub place: usize,
    /// The line that the player chooses at the door.
    pub entrance: &'static str,
}

impl Part {
    /// A player who has no account yet.
    pub const fn new(place: usize) -> Self {
        Self {
            place,
            entrance: "sign_up",
        }
    }

    /// What the player does next.
    pub fn action(self, memory: &Dynamic) -> Option<Action> {
        let other = NAMES[1 - self.place];
        match word(memory, &["page"]).as_str() {
            "door" => chooses(memory, self.entrance),
            "form" => self.writes(memory),
            "lobby" => self.gathers(memory),
            // The friends come after them.
            "parties" => Some(Action::Presses(ScreenButton::Next)),
            "friends" => match tie(memory, other).as_str() {
                "" => chooses(memory, "add"),
                "asked" => None,
                "friend" if self.place == 0 => Some(Action::Presses(ScreenButton::Cancel)),
                _ => chooses(memory, &format!("friend {other}")),
            },
            "friend" if tie(memory, other) == "asks" => chooses(memory, "accept"),
            "friend" if self.place == 1 && tie(memory, other) == "friend" => chooses(memory, "join"),
            "friend" => Some(Action::Presses(ScreenButton::Cancel)),
            _ => None,
        }
    }

    /// The first player waits for the other one, who asks for everything and comes into a game that goes on.
    fn gathers(self, memory: &Dynamic) -> Option<Action> {
        let is_together = list(memory, &["known", "party"]).len() == NAMES.len();
        if part(memory, &["known", "is_open"]).as_bool() == Ok(true) {
            return chooses(memory, "come_in");
        }
        match (self.place, is_together) {
            (0, true) => chooses(memory, "play"),
            (0, false) if tie(memory, NAMES[1]) == "asks" => Some(Action::Presses(ScreenButton::Next)),
            (1, false) => Some(Action::Presses(ScreenButton::Next)),
            _ => None,
        }
    }

    fn writes(self, memory: &Dynamic) -> Option<Action> {
        let field = chosen(memory);
        let written = word(memory, &["form", "written", &field]);
        let wanted = match field.as_str() {
            "name" => NAMES[self.place],
            "friend" => NAMES[1 - self.place],
            "password" | "again" => PASSWORD,
            _ => return Some(Action::Presses(ScreenButton::Confirm)),
        };
        if written == wanted {
            return Some(Action::Writes("\n".to_owned()));
        }
        // One letter after the other, as a keyboard gives them.
        let next = wanted.strip_prefix(&written).and_then(|left| left.chars().next());
        Some(Action::Writes(
            next.map_or_else(|| "\u{8}".to_owned(), String::from),
        ))
    }
}

/// What another player is for the one of these menus.
fn tie(memory: &Dynamic, name: &str) -> String {
    let friends = list(memory, &["known", "friends"]);
    let friend = friends.iter().find(|friend| word(friend, &["name"]) == name);
    friend.map(|friend| word(friend, &["tie"])).unwrap_or_default()
}

/// The line the player is on.
pub fn chosen(memory: &Dynamic) -> String {
    let lines = list(memory, &["board", "lines"]);
    let line = lines.get(number(memory, &["board", "line"]) as usize);
    line.map(|line| word(line, &["id"])).unwrap_or_default()
}

/// What the player does to choose a line, once it can be.
pub fn chooses(memory: &Dynamic, id: &str) -> Option<Action> {
    let lines = list(memory, &["board", "lines"]);
    let line = lines.iter().find(|line| word(line, &["id"]) == id)?;
    let is_open = part(line, &["is_open"]).as_bool() == Ok(true);
    let button = if chosen(memory) == id {
        ScreenButton::Confirm
    } else {
        ScreenButton::Down
    };
    is_open.then_some(Action::Presses(button))
}

/// Makes the players of two computers meet and start a game.
pub fn meet(computers: &mut [Computer; 2]) {
    go_through_menus(computers, |computers| {
        computers.iter_mut().all(|computer| computer.shared().is_some())
    });
}

/// Lets the players try to meet until something happens.
pub fn go_through_menus(computers: &mut [Computer], is_done: impl Fn(&mut [Computer]) -> bool) {
    let start = Instant::now();
    for tick in 0.. {
        for (place, computer) in computers.iter_mut().enumerate() {
            computer.acts(Part::new(place), tick);
        }
        if is_done(computers) {
            return;
        }
        let memories: Vec<_> = computers.iter().map(Computer::memory).collect();
        assert!(
            start.elapsed() < LONGEST_MEETING,
            "the players do not meet: {memories:#?}"
        );
        thread::sleep(REST);
    }
}

impl Computer {
    /// Runs a tick of the menus where the player does something.
    pub fn acts(&mut self, part: Part, tick: u32) {
        let action = tick
            .is_multiple_of(PRESS_TICKS)
            .then(|| part.action(self.memory()));
        self.run_own(action.flatten());
    }
}

/// What a player does without any plan, whatever is on the screen.
pub struct Hand {
    mode: Option<&'static str>,
    chance: Rng,
    state: ControlState,
}

impl Hand {
    /// A player who always does the same.
    pub fn new(seed: u64) -> Self {
        Self {
            mode: None,
            chance: Rng::with_seed(seed),
            state: ControlState::default(),
        }
    }

    /// The same player, who chooses a mode where the modes are listed instead of the first one.
    pub fn choosing(self, mode: Option<&'static str>) -> Self {
        Self { mode, ..self }
    }

    /// The mode that the player chooses, or nothing for the first one.
    pub const fn mode(&self) -> Option<&'static str> {
        self.mode
    }

    /// What the player does during a battle.
    pub fn fights(&mut self) -> ControlState {
        let chance = &mut self.chance;
        if chance.u32(0..25) == 0 {
            let axis = |chance: &mut Rng| chance.f32() * 2.0 - 1.0;
            self.state.stick = Vec2::new(axis(chance), axis(chance)).clamp_length_max(1.0);
        }
        let buttons = [
            (&mut self.state.jump, 12),
            (&mut self.state.attack, 8),
            (&mut self.state.special, 20),
            (&mut self.state.burst, 60),
            (&mut self.state.next_target, 60),
            (&mut self.state.ally_target, 200),
            (&mut self.state.exchange, 200),
        ];
        for (button, ticks) in buttons {
            *button ^= chance.u32(0..ticks) == 0;
        }
        self.state.buttons = Default::default();
        self.state
    }

    /// What the player does before a battle of the party, which goes on once everybody has chosen a force.
    pub fn prepares(&mut self) -> ControlState {
        self.presses(&[
            (ScreenButton::Confirm, 60),
            (ScreenButton::Right, 40),
            (ScreenButton::Left, 60),
        ])
    }

    /// What the player does in a menu, most often to go on.
    pub fn chooses(&mut self) -> ControlState {
        self.presses(&[
            (ScreenButton::Confirm, 14),
            (ScreenButton::Start, 60),
            (ScreenButton::Down, 40),
            (ScreenButton::Up, 60),
            (ScreenButton::Right, 40),
            (ScreenButton::Left, 60),
            (ScreenButton::Extra, 300),
            (ScreenButton::Cancel, 400),
        ])
    }

    /// Presses one of some buttons at most, each one every so many ticks.
    fn presses(&mut self, buttons: &[(ScreenButton, u32)]) -> ControlState {
        let chance = &mut self.chance;
        let pressed = buttons.iter().find(|(_, ticks)| chance.u32(0..*ticks) == 0);
        let mut state = ControlState::default();
        state.buttons.extend(pressed.map(|(button, _)| *button));
        state
    }
}
