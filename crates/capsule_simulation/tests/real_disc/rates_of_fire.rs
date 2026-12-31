//! The ticks at which the shots of a borg leave, and those it stays still for when nothing leaves.

use capsule_content::definition::common::DefinitionId;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::Duel;
use crate::support::libraries;

/// Far enough for a borg to shoot rather than strike.
const DISTANCE: f32 = 1600.0;
/// Ticks from a press to the next one.
const PRESS_PERIOD: u32 = 4;
/// Ticks a borg runs for before the first press.
const RUN_TICKS: u32 = 20;
/// How many ticks before or after its tick a shot can leave.
const TICK_LEEWAY: u32 = 1;
/// Longer than any of the attacks.
const ATTACK_TICKS: u32 = 200;

/// What the player does with the button.
#[derive(Clone, Copy, Debug)]
enum Presses {
    /// Again and again.
    Repeated,
    /// Again and again while the borg runs to the side.
    RepeatedInRun,
    Held,
}

impl Presses {
    fn command(self, ammunition: &str, tick: u32) -> UnitCommand {
        let runs = matches!(self, Self::RepeatedInRun);
        let is_pressed = match self {
            Self::Held => true,
            Self::Repeated => tick.is_multiple_of(PRESS_PERIOD),
            Self::RepeatedInRun => tick >= RUN_TICKS && tick.is_multiple_of(PRESS_PERIOD),
        };
        UnitCommand {
            attack: is_pressed && ammunition == "shot",
            special: is_pressed && ammunition == "special",
            stick: if runs { Vec2::NEG_X } else { Vec2::ZERO },
            ..UnitCommand::default()
        }
    }
}

/// The shots of a borg, and the ticks its ammunition goes down at.
const VOLLEYS: &[(&str, Presses, &str, &[u32])] = &[
    ("pl0007", Presses::RepeatedInRun, "shot", &[24, 43, 54, 66]),
    ("pl0100", Presses::Repeated, "shot", &[16, 26, 34, 42, 50, 58]),
    ("pl0104", Presses::Repeated, "special", &[69]),
    ("pl0105", Presses::Repeated, "shot", &[16, 26, 34, 42, 50]),
    ("pl0108", Presses::Repeated, "shot", &[2, 10, 18, 26, 34, 42]),
    ("pl0402", Presses::Repeated, "special", &[29, 85, 141]),
    ("pl0501", Presses::RepeatedInRun, "shot", &[47, 111, 175]),
    ("pl0501", Presses::Repeated, "special", &[9, 25, 41, 57, 73]),
    ("pl0502", Presses::RepeatedInRun, "shot", &[39, 80, 120, 160]),
    ("pl0504", Presses::Repeated, "shot", &[38, 142]),
    ("pl0504", Presses::Repeated, "special", &[64]),
    ("pl0511", Presses::Repeated, "shot", &[1, 21, 41, 61, 81]),
    (
        "pl0604_as_pl0605",
        Presses::Repeated,
        "shot",
        &[5, 29, 53, 77, 101],
    ),
    (
        "pl0604_as_pl0605",
        Presses::RepeatedInRun,
        "shot",
        &[25, 49, 73, 97, 121],
    ),
    ("pl0606", Presses::Held, "shot", &[11, 38, 65, 92, 119]),
    (
        "pl0610_as_pl0611",
        Presses::RepeatedInRun,
        "shot",
        &[23, 26, 29, 32, 35, 39, 42, 45],
    ),
    ("pl061a", Presses::Held, "shot", &[11, 18, 25, 32, 39]),
    ("pl0620", Presses::Repeated, "special", &[1, 97]),
    ("pl0802", Presses::Held, "shot", &[10, 35, 60, 85, 110]),
    ("pl0804", Presses::RepeatedInRun, "shot", &[21, 62, 109]),
    ("pl0900", Presses::Repeated, "shot", &[8, 56, 104, 152]),
    ("pl0a02", Presses::Repeated, "shot", &[1, 21, 41]),
    ("pl0a05", Presses::RepeatedInRun, "shot", &[32, 38, 44, 110, 116]),
    ("pl0b00", Presses::RepeatedInRun, "shot", &[33, 38, 43, 48]),
    ("pl0c01", Presses::Repeated, "special", &[4, 52]),
];

#[test]
fn the_shots_of_a_borg_leave_at_their_own_pace() {
    for library in libraries() {
        let mut late = Vec::new();
        for &(borg, presses, ammunition, expected) in VOLLEYS {
            let id = borg.parse().expect("a valid name");
            let mut duel = Duel::untouched(library, &id, DISTANCE);
            let count = |duel: &Duel| duel.state(duel.fighter).ammunition[ammunition].count;
            let last = expected.last().expect("a shot") + TICK_LEEWAY;
            let shots = (0..last).filter(|&tick| {
                let left = count(&duel);
                duel.run(1, |_| presses.command(ammunition, tick));
                count(&duel) < left
            });
            let shots: Vec<_> = shots.map(|tick| tick + 1).collect();
            let is_right = shots.len() == expected.len()
                && shots
                    .iter()
                    .zip(expected)
                    .all(|(shot, tick)| shot.abs_diff(*tick) <= TICK_LEEWAY);
            if !is_right {
                late.push(format!(
                    "{borg} {presses:?} {ammunition}: {shots:?} for {expected:?}"
                ));
            }
        }
        assert!(late.is_empty(), "{late:#?}");
    }
}

/// Special attacks, with the ticks they last without any ammunition.
const VAIN_SPECIALS: &[(&str, u32)] = &[("pl0300", 27), ("pl0303", 16), ("pl0304", 33), ("pl030b", 27)];

#[test]
fn a_special_attack_without_ammunition_ends_where_it_would_have_shot() {
    for library in libraries() {
        for &(borg, expected) in VAIN_SPECIALS {
            let id: DefinitionId = borg.parse().expect("a valid name");
            let mut duel = Duel::without(library, &id, "special", DISTANCE);
            duel.run(1, |_| UnitCommand {
                special: true,
                ..UnitCommand::default()
            });
            let ticks = (0..ATTACK_TICKS).take_while(|_| {
                let is_special = duel.state(duel.fighter).body.role == "special";
                duel.run(1, |_| UnitCommand::default());
                is_special
            });
            let ticks = u32::try_from(ticks.count()).expect("some ticks");
            assert!(
                ticks.abs_diff(expected) <= TICK_LEEWAY,
                "{borg}: {ticks} for {expected}"
            );
        }
    }
}

/// What shoots its beams once its turrets have turned to the target, long after it has spent them.
const FORT: &str = "pl0e00";
const FORT_LEAST_AIM_TICKS: u32 = 20;

#[test]
fn a_fort_spends_its_special_attack_long_before_its_turrets_shoot_it() {
    for library in libraries() {
        let fort = FORT.parse().expect("a valid name");
        let mut duel = Duel::untouched(library, &fort, DISTANCE);
        let count = |duel: &Duel| duel.state(duel.fighter).ammunition["special"].count;
        let (full, before) = (count(&duel), duel.battle.projectiles().len());
        let mut spent = None;
        let mut shot = None;
        for tick in 0..ATTACK_TICKS {
            duel.run(1, |_| UnitCommand {
                special: tick == 0,
                ..UnitCommand::default()
            });
            if count(&duel) < full {
                spent = spent.or(Some(tick));
            }
            if duel.battle.projectiles().len() > before {
                shot = shot.or(Some(tick));
            }
        }
        let aim_ticks = shot.expect("some beams") - spent.expect("less ammunition");
        assert!(aim_ticks >= FORT_LEAST_AIM_TICKS, "{aim_ticks}");
    }
}
