//! Where some attacks take their unit, to the tick, when nothing touches its target.

use std::ops::Range;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3};

use crate::duel::Duel;
use crate::support::libraries;

/// How far a unit can be from its place.
const LEEWAY: f32 = 1.0;
/// Ticks a unit holds its jump for, and tick it attacks at after that.
const JUMP_TICKS: u32 = 20;
const ATTACK_IN_THE_AIR: u32 = 26;
const LATE_ATTACK_IN_THE_AIR: u32 = 60;
/// Ticks from a press to the next one.
const PRESS_PERIOD: u32 = 20;
const HASTY_PERIOD: u32 = 4;
/// Ticks a unit holds the button that charges its shot for, among which it jumps.
const CHARGE_TICKS: u32 = 151;
const JUMP_IN_CHARGE: Range<u32> = 120..145;
/// Ticks a unit runs ahead for, and tick it attacks at among them.
const RUN_TICKS: u32 = 61;
const ATTACK_IN_THE_RUN: u32 = 40;
/// Ticks at which a unit attacks after its jump, one strike after the other.
const ATTACKS_IN_THE_AIR: [u32; 5] = [26, 40, 54, 68, 82];
/// Ticks a unit tilts its stick for after its jump, twice, and tick it attacks at meanwhile.
const DASHES: [Range<u32>; 2] = [22..25, 28..61];
const ATTACK_IN_THE_DASH: u32 = 34;

/// An attack, and where it takes its unit.
struct ExactWay {
    borg: &'static str,
    /// How far ahead of the unit its target is.
    distance: f32,
    /// Ticks before it attacks, after which its target is as far in its idle clip as the one of the original.
    wait: u32,
    command: fn(u32) -> UnitCommand,
    /// Some ticks, with where the unit is then from where it started: to its side, up and ahead.
    places: &'static [(usize, [f32; 3])],
}

const WAYS: &[ExactWay] = &[
    // It sets off in the tick after the one its turn ends in, slides for its twenty ticks and turns before its clip takes it on.
    ExactWay {
        borg: "pl062a",
        distance: 300.0,
        wait: 0,
        command: strike,
        places: &[
            (2, [0.0, 0.0, 0.0]),
            (5, [-0.1, 0.0, 68.1]),
            (17, [13.6, 0.0, 345.7]),
            (37, [223.0, 0.0, 347.0]),
            (41, [237.5, 0.0, 344.9]),
        ],
    },
    // Its target is right behind it once it has gone past: it turns to it by the left.
    ExactWay {
        borg: "pl0400",
        distance: 350.0,
        wait: 0,
        command: use_special,
        places: &[
            (21, [0.0, 0.0, 0.0]),
            (30, [0.0, 47.7, 356.8]),
            (33, [55.3, 46.5, 460.2]),
            (38, [242.6, 46.7, 478.6]),
        ],
    },
    // It only starts to fall in the tick after the end of its attack.
    ExactWay {
        borg: "pl0903",
        distance: 1600.0,
        wait: 35,
        command: jump_then_use_special,
        places: &[
            (28, [0.0, 242.9, 0.0]),
            (49, [-0.2, 242.9, -315.0]),
            (52, [-0.3, 219.8, -359.1]),
            (68, [-0.4, -9.1, -573.1]),
        ],
    },
    // It leaves the ground as soon as its flight rises.
    ExactWay {
        borg: "pl020d",
        distance: 350.0,
        wait: 0,
        command: use_special,
        places: &[
            (21, [-0.1, 2.6, 19.8]),
            (26, [-0.6, 12.5, 89.1]),
            (37, [-2.5, 53.7, 369.3]),
            (89, [-3.8, 0.0, 567.4]),
        ],
    },
    // It sets off in the very tick its turn ends in.
    ExactWay {
        borg: "pl0202",
        distance: 300.0,
        wait: 0,
        command: strike,
        places: &[
            (2, [0.0, 0.0, 0.0]),
            (5, [-0.1, 0.0, 38.0]),
            (12, [-0.2, 0.0, 113.9]),
            (25, [-0.3, 0.0, 195.4]),
        ],
    },
    // Its shot is over when what its clip says is seen, a tick after.
    ExactWay {
        borg: "pl0a06",
        distance: 1600.0,
        wait: 0,
        command: hold_attack_and_jump,
        places: &[
            (139, [0.0, 74.3, 0.0]),
            (149, [0.0, 228.8, 0.0]),
            (203, [0.0, 444.0, 0.0]),
        ],
    },
    // It waits for its twenty ticks and one more, then dashes.
    ExactWay {
        borg: "pl0703",
        distance: 1600.0,
        wait: 0,
        command: use_special,
        places: &[
            (28, [0.0, 0.0, 0.0]),
            (48, [0.0, 0.0, 2000.0]),
            (54, [0.0, 0.0, 2210.9]),
            (103, [0.0, 0.0, 2430.9]),
        ],
    },
    // A strike that a press calls leaves it where it is in the tick it starts in.
    ExactWay {
        borg: "pl0610",
        distance: 300.0,
        wait: 0,
        command: strike_again_and_again,
        places: &[
            (15, [2.5, 0.0, 92.2]),
            (19, [4.4, 0.0, 161.1]),
            (23, [6.8, 0.0, 251.1]),
            (62, [7.4, 0.0, 273.3]),
        ],
    },
    // Its rush goes through its target, and comes back through it.
    ExactWay {
        borg: "pl0615",
        distance: 350.0,
        wait: 0,
        command: use_special,
        places: &[
            (53, [-0.4, 17.3, 358.0]),
            (56, [-97.2, 20.1, 502.3]),
            (62, [-394.7, 20.4, 395.5]),
            (67, [-289.3, 20.1, 141.9]),
            (75, [-9.5, 18.8, 396.0]),
            (86, [55.8, -11.2, 1052.7]),
        ],
    },
    // Its strike comes down to its target, and slows down from the tick it starts in.
    ExactWay {
        borg: "pl0402",
        distance: 300.0,
        wait: 0,
        command: jump_then_strike,
        places: &[
            (28, [0.0, 153.2, 0.0]),
            (31, [0.0, 139.3, 68.8]),
            (34, [0.0, 130.5, 121.4]),
            (37, [0.0, 124.1, 161.5]),
            (87, [0.0, -8.0, 313.8]),
        ],
    },
    // Each strike of a chain in the air sets off from where the last one has left it.
    ExactWay {
        borg: "pl0304",
        distance: 300.0,
        wait: 0,
        command: jump_then_strike_again_and_again,
        places: &[
            (28, [0.0, 156.2, 0.0]),
            (40, [0.1, -7.8, 254.9]),
            (55, [0.1, -4.8, 379.8]),
            (76, [0.2, -44.0, 65.3]),
        ],
    },
    // It takes off once it has stopped, and comes down on its target.
    ExactWay {
        borg: "pl0701",
        distance: 900.0,
        wait: 0,
        command: run_then_strike,
        places: &[
            (25, [0.0, 0.0, 500.0]),
            (42, [0.0, 0.0, 500.0]),
            (61, [0.0, 114.5, 700.8]),
            (64, [0.0, -2.2, 730.9]),
            (78, [0.0, -0.2, 871.4]),
            (95, [0.1, 0.0, 946.7]),
        ],
    },
    // The step of the clip it leaves is still made in the tick its strike starts in.
    ExactWay {
        borg: "pl0602",
        distance: 900.0,
        wait: 0,
        command: run_then_strike,
        places: &[
            (21, [0.0, 0.0, 735.0]),
            (35, [0.0, 0.0, 1295.0]),
            (40, [0.0, 0.0, 1332.6]),
            (52, [0.0, 0.0, 1332.6]),
            (61, [0.0, 0.0, 1222.0]),
        ],
    },
    // It walks on as it shoots.
    ExactWay {
        borg: "pl0904",
        distance: 1800.0,
        wait: 0,
        command: run_then_strike,
        places: &[
            (16, [0.7, 0.0, 288.0]),
            (25, [0.1, 0.0, 421.3]),
            (40, [0.1, 0.0, 421.3]),
            (60, [-0.9, 0.0, 541.3]),
        ],
    },
    // What it strikes with on the floor slides with its clip, and stops with it.
    ExactWay {
        borg: "pl0007",
        distance: 300.0,
        wait: 0,
        command: jump_then_strike_again_and_again,
        places: &[
            (42, [0.0, 439.0, 0.0]),
            (56, [4.3, -26.6, 300.6]),
            (73, [-217.5, -26.1, 93.4]),
            (89, [-217.5, 0.0, 93.4]),
            (98, [-82.6, 0.0, 215.1]),
            (119, [-82.6, 0.0, 215.1]),
        ],
    },
    // Its boost has not set off yet: it shoots as it does in the air, and no longer boosts.
    ExactWay {
        borg: "pl0501",
        distance: 1800.0,
        wait: 0,
        command: jump_then_strike_as_it_dashes,
        places: &[(60, [0.0, 0.0, 0.0]), (150, [0.0, 0.0, 0.0])],
    },
    // A press only calls the next slash once its clip has said so in the tick before.
    ExactWay {
        borg: "pl0205",
        distance: 1600.0,
        wait: 0,
        command: strike_in_haste,
        places: &[
            (5, [0.0, 0.0, 132.8]),
            (21, [0.0, 0.0, 221.8]),
            (24, [0.0, 0.0, 441.4]),
            (27, [0.0, 0.0, 553.8]),
            (188, [0.0, 0.0, 1528.9]),
        ],
    },
    // It has no target once it has gone past: its next slash plays at its own pace as soon as it is called.
    ExactWay {
        borg: "pl0206",
        distance: 1600.0,
        wait: 0,
        command: strike_in_haste,
        places: &[
            (25, [0.0, 0.0, 101.1]),
            (49, [0.0, 0.0, 182.6]),
            (158, [0.0, 0.0, 351.1]),
            (181, [0.0, 0.0, 426.2]),
            (200, [0.0, 0.0, 487.2]),
        ],
    },
    // The clip that ends its flight starts at the end of the last tick of the flight, so that it falls in time.
    ExactWay {
        borg: "pl040b",
        distance: 500.0,
        wait: 0,
        command: jump_then_strike_late,
        places: &[
            (62, [0.0, -8.4, 0.0]),
            (77, [0.0, 21.4, 440.3]),
            (105, [0.0, 0.0, 872.3]),
            (120, [0.0, 0.0, 872.3]),
        ],
    },
    // Its strike goes on in the tick after the one its slide ends in, so that it takes off in time.
    ExactWay {
        borg: "pl0615",
        distance: 900.0,
        wait: 0,
        command: run_then_strike,
        places: &[
            (40, [-0.3, 0.0, 878.6]),
            (60, [-0.3, 0.0, 1018.7]),
            (63, [-0.3, 117.0, 1014.9]),
            (80, [-0.3, 627.0, 1014.9]),
            (100, [-0.3, 225.0, 1014.9]),
        ],
    },
];

fn strike(tick: u32) -> UnitCommand {
    UnitCommand {
        attack: tick == 0,
        ..UnitCommand::default()
    }
}

fn strike_again_and_again(tick: u32) -> UnitCommand {
    UnitCommand {
        attack: tick.is_multiple_of(PRESS_PERIOD),
        ..UnitCommand::default()
    }
}

fn strike_in_haste(tick: u32) -> UnitCommand {
    UnitCommand {
        attack: tick.is_multiple_of(HASTY_PERIOD),
        ..UnitCommand::default()
    }
}

fn use_special(tick: u32) -> UnitCommand {
    UnitCommand {
        special: tick == 0,
        ..UnitCommand::default()
    }
}

fn jump_then_use_special(tick: u32) -> UnitCommand {
    UnitCommand {
        jump: tick < JUMP_TICKS,
        special: tick == ATTACK_IN_THE_AIR,
        ..UnitCommand::default()
    }
}

fn jump_then_strike(tick: u32) -> UnitCommand {
    UnitCommand {
        jump: tick < JUMP_TICKS,
        attack: tick == ATTACK_IN_THE_AIR,
        ..UnitCommand::default()
    }
}

fn jump_then_strike_late(tick: u32) -> UnitCommand {
    UnitCommand {
        jump: tick < JUMP_TICKS,
        attack: tick == LATE_ATTACK_IN_THE_AIR,
        ..UnitCommand::default()
    }
}

fn jump_then_strike_again_and_again(tick: u32) -> UnitCommand {
    UnitCommand {
        jump: tick < JUMP_TICKS,
        attack: ATTACKS_IN_THE_AIR.contains(&tick),
        ..UnitCommand::default()
    }
}

fn jump_then_strike_as_it_dashes(tick: u32) -> UnitCommand {
    let dashes = DASHES.iter().any(|ticks| ticks.contains(&tick));
    UnitCommand {
        stick: if dashes { Vec2::Y } else { Vec2::ZERO },
        jump: tick < JUMP_TICKS,
        attack: tick == ATTACK_IN_THE_DASH,
        ..UnitCommand::default()
    }
}

fn run_then_strike(tick: u32) -> UnitCommand {
    UnitCommand {
        stick: if tick < RUN_TICKS { Vec2::Y } else { Vec2::ZERO },
        attack: tick == ATTACK_IN_THE_RUN,
        ..UnitCommand::default()
    }
}

fn hold_attack_and_jump(tick: u32) -> UnitCommand {
    UnitCommand {
        attack: tick < CHARGE_TICKS,
        jump: JUMP_IN_CHARGE.contains(&tick),
        ..UnitCommand::default()
    }
}

impl ExactWay {
    /// Where it does not take its unit in time.
    fn lost(&self, library: &ContentLibrary) -> Vec<String> {
        let borg = self.borg.parse().expect("a valid name");
        let mut duel = Duel::untouched(library, &borg, self.distance);
        duel.run(self.wait, |_| UnitCommand::default());
        let start = duel.state(duel.fighter).position;
        let last = self.places.iter().map(|place| place.0).max();
        let mut way = vec![Vec3::ZERO];
        for tick in 0..last.expect("a place") as u32 {
            duel.run(1, |_| (self.command)(tick));
            way.push(duel.state(duel.fighter).position - start);
        }
        let places = self.places.iter().filter(|(tick, place)| {
            let gap = way[*tick] - Vec3::from(*place);
            gap.length() > LEEWAY
        });
        places
            .map(|(tick, place)| format!("{} at {tick}: {} for {place:?}", self.borg, way[*tick]))
            .collect()
    }
}

#[test]
fn an_attack_takes_its_unit_to_its_place_in_the_very_tick() {
    for library in libraries() {
        let lost: Vec<_> = WAYS.iter().flat_map(|way| way.lost(library)).collect();
        assert!(lost.is_empty(), "{lost:#?}");
    }
}
