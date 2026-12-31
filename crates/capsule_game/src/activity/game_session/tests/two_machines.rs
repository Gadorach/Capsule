//! The same battle on two machines that only share what the players give, a few ticks late as over a network.

use std::collections::VecDeque;
use std::path::Path;

use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::word;
use capsule_screen::input::ScreenButton;
use capsule_simulation::battle::UnitThreads;
use fastrand::Rng;
use glam::Vec2;

use super::played_session::PlayedSession;
use crate::battle::{SeatControl, TickInputs, ViewAim};
use crate::input::{ControlPorts, ControlState};
use crate::tested_discs::{discs, library};

/// Stages of the battles, one after the other.
const STAGES: [&str; 6] = ["st00", "st01", "st04", "st05", "st08", "st0c"];
/// Battles played each time, and those played when somebody wants to see many borgs.
const FEW_BATTLES: usize = 3;
const MANY_BATTLES: usize = 24;
/// Borgs of each of the four forces of a battle.
const SQUAD: usize = 3;
/// Ticks of a battle whose time is over, and those that are played, with what comes before and after it.
const BATTLE_TICKS: u32 = 900;
const PLAYED_TICKS: u32 = 1_800;
/// Ticks between what a player asks for and the moment both machines follow it.
const DELAY: usize = 4;
/// Ticks between two looks at everything the battle writes.
const HIDDEN_TICKS: u32 = 97;
/// Ticks between two pictures of the machine that draws some.
const PICTURE_TICKS: u32 = 7;
/// Ticks when the second player stops the battle, then goes on with it.
const PAUSES: [u32; 2] = [700, 760];
/// What is written of something the scripts keep whose type is not known, and could hide a difference.
const HIDDEN: &str = "unknown ";
/// Lines shown of what differs.
const SHOWN_LINES: usize = 40;

/// The cameras of the second machine, which look at the same battle in another way.
fn with_other_cameras(mut library: ContentLibrary) -> ContentLibrary {
    for camera in library.cameras.values_mut() {
        camera.field_of_view *= 1.4;
        camera.start_distance *= 0.5;
        camera.horizontal_follow = 0.7;
        camera.pitch = 30.0;
        camera.target.turn_limit /= 3.0;
        for layout in &mut camera.layouts {
            layout.distance *= 1.7;
            layout.parts.iter_mut().for_each(|part| part[2] *= 0.75);
        }
    }
    library
}

/// A battle between two players, each with the machine at its side.
fn request(library: &ContentLibrary, battle: usize) -> String {
    let borgs: Vec<_> = library.own_borgs().map(|(id, _)| id).collect();
    let mut chance = Rng::with_seed(battle as u64);
    let mut squad = || {
        let members = (0..SQUAD).filter_map(|_| chance.choice(&borgs));
        let members = members.map(|borg| format!(r#"#{{ borg: "{borg}", colour: "normal", level: 5 }}"#));
        members.collect::<Vec<_>>().join(", ")
    };
    let mut team = |port: usize, side: i32| {
        format!(
            r#"#{{ has_energy: true, only_players_cost: true, commanders: [
                #{{ is_player: true, port: {port}, view: {port},
                    squad: [{}], start: #{{ place: [{}, 0.0, 300.0] }} }},
                #{{ commander: "commander_01", skill: 12,
                    squad: [{}], start: #{{ place: [{}, 0.0, -300.0] }} }},
            ] }}"#,
            squad(),
            side * 700,
            squad(),
            side * 700,
        )
    };
    format!(
        r#"#{{
            plan: #{{
                stage: "{}", obstacles: 3, teams: [{}, {}],
                ending: #{{ time_out: "draw", time: {BATTLE_TICKS} }},
            }},
            number: 1, names: ["", "", "", ""], next: "versus_battle",
            arguments: #{{ setup: #{{ players: [#{{ name: "" }}, #{{ name: "" }}, #{{ name: "" }}, #{{ name: "" }}] }} }},
        }}"#,
        STAGES[battle % STAGES.len()],
        team(0, -1),
        team(1, 1),
    )
}

/// What a player does with its controller, without any plan.
#[derive(Debug)]
struct Hand {
    chance: Rng,
    state: ControlState,
}

impl Hand {
    fn new(seed: u64) -> Self {
        Self {
            chance: Rng::with_seed(seed),
            state: ControlState::default(),
        }
    }

    fn next(&mut self) -> ControlState {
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
        self.state
    }
}

/// A machine, and the player who sits in front of it.
struct Machine {
    game: PlayedSession,
    port: usize,
}

impl Machine {
    /// What the player of the machine gives for a tick, as the views of the machine make it.
    fn gives(&mut self, state: ControlState) -> (ControlState, Option<ViewAim>) {
        let mut ports = ControlPorts::default();
        *ports.plug(self.port).expect("a controller") = state;
        let inputs = self
            .game
            .inputs(&ports)
            .unwrap_or_else(|error| panic!("{error:?}"));
        let aim = inputs.aims.get(&SeatControl::Port(self.port));
        (state, aim.copied())
    }

    fn state(&self) -> String {
        word(self.game.memory(), &["lead", "state"])
    }
}

/// What both players give for a tick.
fn together(given: [(ControlState, Option<ViewAim>); 2]) -> TickInputs {
    let mut inputs = TickInputs::default();
    for (port, (state, aim)) in given.into_iter().enumerate() {
        *inputs.controls.plug(port).expect("a controller") = state;
        inputs.aims.extend(aim.map(|aim| (SeatControl::Port(port), aim)));
    }
    inputs
}

/// What is not the same in the two battles, line by line.
fn differences(machines: &[Machine; 2]) -> String {
    let [first, second] = machines
        .each_ref()
        .map(|machine| machine.game.view().map(|view| format!("{:#?}", view.battle())));
    let (Some(first), Some(second)) = (first, second) else {
        return "only one machine has a battle".to_owned();
    };
    let mut place = Vec::new();
    let mut lines = Vec::new();
    for (one, other) in first.lines().zip(second.lines()) {
        let depth = one.len() - one.trim_start().len();
        place.retain(|(known, _): &(usize, &str)| *known < depth);
        if one != other {
            let place: Vec<_> = place.iter().map(|(_, line)| line.trim()).collect();
            lines.push(format!("{} {} <> {}", place.join(" "), one.trim(), other.trim()));
        }
        place.push((depth, one));
    }
    lines.truncate(SHOWN_LINES);
    lines.join("\n")
}

/// The two machines, which have nothing in common.
fn machines(disc: &Path) -> [Machine; 2] {
    let start = |port, threads, change: fn(ContentLibrary) -> ContentLibrary| {
        let library = library(disc).map(change);
        let game = library.and_then(|library| PlayedSession::played(library, threads));
        Machine {
            game: game.unwrap_or_else(|error| panic!("{error:?}")),
            port,
        }
    };
    [
        start(0, UnitThreads::One, |library| library),
        start(1, UnitThreads::Several, with_other_cameras),
    ]
}

/// Plays a battle on both machines, and looks at both after each tick.
fn compare(machines: &mut [Machine; 2], battle: usize) {
    let request = request(machines[0].game.library(), battle);
    for machine in &mut *machines {
        let opened = machine.game.open_with("battle_opening", &request);
        opened.unwrap_or_else(|error| panic!("{error:?}\n{request}"));
    }
    let mut hands = [Hand::new(battle as u64 + 100), Hand::new(battle as u64 + 200)];
    let mut waiting: VecDeque<_> = (0..DELAY).map(|_| together(Default::default())).collect();
    let mut states = Vec::new();
    for tick in 0..PLAYED_TICKS {
        let [first, second] = &mut *machines;
        let mut asked = hands.each_mut().map(Hand::next);
        if PAUSES.contains(&tick) {
            asked[1].buttons.extend([ScreenButton::Start]);
        }
        waiting.push_back(together([first.gives(asked[0]), second.gives(asked[1])]));
        let inputs = waiting.pop_front().expect("what was given some ticks ago");
        for machine in &mut *machines {
            let result = machine.game.play_with(&inputs);
            result.unwrap_or_else(|error| panic!("battle {battle}, tick {tick}: {error:?}\n{request}"));
        }
        if tick % PICTURE_TICKS == 0 {
            machines[1].game.draw(0.5);
        }
        let digests = machines
            .each_ref()
            .map(|machine| machine.game.view().map(|view| view.battle().digest()));
        assert!(
            digests[0] == digests[1],
            "battle {battle}, tick {tick}, {:?}\n{request}\n{}",
            machines.each_ref().map(Machine::state),
            differences(machines)
        );
        if tick.is_multiple_of(HIDDEN_TICKS)
            && let Some(view) = machines[0].game.view()
        {
            let text = format!("{:#?}", view.battle());
            let hidden: Vec<_> = text.lines().filter(|line| line.contains(HIDDEN)).collect();
            assert!(hidden.is_empty(), "{hidden:?}");
        }
        let [state, other] = machines.each_ref().map(Machine::state);
        assert_eq!(state, other, "battle {battle}, tick {tick}");
        if states.last() != Some(&state) {
            states.push(state);
        }
    }
    let [first, second] = machines.each_ref().map(|machine| {
        let view = machine.game.view().expect("the battle is there until the end");
        format!("{:?}", view.camera(0, 1.0))
    });
    assert_ne!(first, second, "each machine has its own cameras");
    for state in ["playing", "over", "results"] {
        assert!(
            states.iter().any(|known| known == state),
            "battle {battle}: {states:?}"
        );
    }
}

/// Plays some battles of each disc on two machines.
fn compare_battles(count: usize) {
    for disc in discs() {
        let mut machines = machines(&disc);
        (0..count).for_each(|battle| compare(&mut machines, battle));
    }
}

#[test]
fn two_machines_with_the_same_inputs_have_the_same_battle() {
    compare_battles(FEW_BATTLES);
}

#[test]
#[ignore = "plays as many battles as it takes to see most of the borgs"]
fn two_machines_have_the_same_battle_with_most_of_the_borgs() {
    compare_battles(MANY_BATTLES);
}
