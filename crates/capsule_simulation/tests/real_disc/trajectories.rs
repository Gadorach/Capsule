//! What the attacks do to the place of a unit, tick by tick, when nothing touches its target.

use std::ops::Range;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3};

use crate::duel::{Duel, attack_every};
use crate::side_step::push;
use crate::support::libraries;

/// How far a unit can be from its place.
const LEEWAY: f32 = 12.0;
/// How far it can be to the side: a unit also turns to what its target does as it waits, and slides beside a head it lands on.
const SIDE_LEEWAY: f32 = 30.0;
/// How many ticks before or after the tick it must be there.
const TICK_LEEWAY: u32 = 2;
/// Distance the shots that end with nothing in their way leave from.
const FAR: f32 = 1600.0;
/// Longer than any of these shots.
const SHOT_TICKS: u32 = 200;

/// An attack, and where it takes its unit.
struct Flight {
    borg: &'static str,
    distance: f32,
    /// Ticks both stand before it: a body that floats goes up and down as it stands, and its unit goes further to it when it is high.
    wait: u32,
    /// Ticks at which each button is held.
    attack: Range<u32>,
    special: Range<u32>,
    jump: Range<u32>,
    /// Some ticks, with how far ahead and how high the unit is then from where it started.
    places: &'static [(u32, f32, f32)],
}

const FLIGHTS: &[Flight] = &[
    Flight {
        borg: "pl0006",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[
            (28, 0.0, 396.2),
            (38, 133.7, 256.2),
            (50, 215.3, 120.6),
            (67, 259.4, 0.0),
        ],
    },
    Flight {
        borg: "pl0209",
        distance: 300.0,
        wait: 38,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (6, 103.1, 5.9),
            (120, 201.3, 0.0),
            (197, 201.3, 445.1),
            (238, 201.3, 0.0),
        ],
    },
    Flight {
        borg: "pl0209",
        distance: 300.0,
        wait: 158,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (6, 104.2, 6.5),
            (120, 229.3, 0.0),
            (197, 229.3, 445.1),
            (238, 229.3, 0.0),
        ],
    },
    Flight {
        borg: "pl0308",
        distance: 350.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[
            (47, 0.0, 683.6),
            (56, 307.2, 406.3),
            (74, 497.4, 251.4),
            (97, 596.3, 0.0),
        ],
    },
    Flight {
        borg: "pl0600",
        distance: 500.0,
        wait: 0,
        attack: 60..61,
        special: 0..0,
        jump: 0..20,
        places: &[
            (42, 0.0, 579.9),
            (82, 447.3, 62.8),
            (85, 708.0, -70.5),
            (92, 877.5, 0.0),
        ],
    },
    Flight {
        borg: "pl0600",
        distance: 1600.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(35, 0.0, 539.3), (42, 0.0, 579.9), (75, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0600",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[(53, 0.0, 843.5), (71, 0.0, 973.0), (110, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0601",
        distance: 1600.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(37, 0.0, 555.6), (43, 0.0, 583.8), (79, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0602",
        distance: 300.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[(101, 70.0, 0.0), (168, 70.0, 649.3), (205, 70.0, 0.0)],
    },
    Flight {
        borg: "pl0602",
        distance: 1600.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(31, 0.0, 297.5), (38, 0.0, 335.3), (67, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0602",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 0..151,
        jump: 120..145,
        places: &[(100, 0.0, 0.0), (168, 0.0, 649.3), (205, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0604",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[
            (28, 0.0, 297.4),
            (35, 158.3, 139.9),
            (56, 289.3, 3.3),
            (81, 303.8, 0.0),
        ],
    },
    Flight {
        borg: "pl0604",
        distance: 1600.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (184, -414.0, 754.2),
            (197, -700.0, 824.7),
            (214, -820.0, 710.3),
            (248, -820.0, 0.0),
        ],
    },
    Flight {
        borg: "pl0604",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 0..151,
        jump: 120..145,
        places: &[
            (12, 0.0, 96.9),
            (23, 152.9, 69.9),
            (97, 277.9, 0.0),
            (175, 277.9, 0.0),
        ],
    },
    Flight {
        borg: "pl0604",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 0..1,
        jump: 0..0,
        places: &[
            (12, 0.0, 96.9),
            (23, 152.9, 69.9),
            (27, 209.8, 42.3),
            (36, 277.9, 0.0),
        ],
    },
    Flight {
        borg: "pl0604_as_pl0605",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[
            (26, 0.0, 61.0),
            (35, 175.2, -32.7),
            (44, 296.9, -96.0),
            (57, 326.1, 0.0),
        ],
    },
    Flight {
        borg: "pl0606",
        distance: 500.0,
        wait: 0,
        attack: 60..61,
        special: 0..0,
        jump: 0..20,
        places: &[
            (45, 0.0, 477.0),
            (72, 289.8, 144.8),
            (84, 473.8, 2.7),
            (101, 525.8, 0.0),
        ],
    },
    Flight {
        borg: "pl0610",
        distance: 1600.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[(135, 0.0, 60.0), (228, 0.0, 665.1), (274, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0610",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 0..151,
        jump: 120..145,
        places: &[
            (16, 0.0, 153.6),
            (29, 172.7, 114.0),
            (100, 325.8, 0.0),
            (175, 325.8, 0.0),
        ],
    },
    Flight {
        borg: "pl0610",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 0..1,
        jump: 0..0,
        places: &[
            (16, 0.0, 153.6),
            (29, 172.7, 114.0),
            (35, 251.6, 61.8),
            (45, 325.8, 0.0),
        ],
    },
    Flight {
        borg: "pl0618",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[
            (59, -414.0, 654.2),
            (72, -700.0, 724.7),
            (88, -820.0, 623.5),
            (121, -820.0, 0.0),
        ],
    },
    Flight {
        borg: "pl061a",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[(61, 0.0, 580.6), (83, 0.0, 614.6), (126, 0.0, 0.0)],
    },
    Flight {
        borg: "pl061e",
        distance: 1600.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(49, 0.0, 565.8), (60, 0.0, 620.8), (103, 0.0, 0.0)],
    },
    Flight {
        borg: "pl061e",
        distance: 1600.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[(71, 0.0, 540.8), (103, 0.0, 565.1), (146, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0705",
        distance: 350.0,
        wait: 0,
        attack: 0..0,
        special: 0..1,
        jump: 0..0,
        places: &[
            (24, 6.0, 0.2),
            (38, 267.0, 0.0),
            (59, 483.4, 0.1),
            (85, 507.5, 0.0),
        ],
    },
    Flight {
        borg: "pl070c",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[
            (28, 0.0, 277.3),
            (55, 289.0, -2.0),
            (67, 474.3, -26.6),
            (83, 538.9, 0.0),
        ],
    },
    Flight {
        borg: "pl070c",
        distance: 500.0,
        wait: 0,
        attack: 60..61,
        special: 0..0,
        jump: 0..20,
        places: &[
            (45, 0.0, 389.4),
            (78, 413.7, 32.8),
            (97, 622.1, -26.6),
            (121, 824.2, 0.0),
        ],
    },
    Flight {
        borg: "pl0802",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[
            (28, 0.0, 332.1),
            (38, 141.7, 182.8),
            (44, 220.1, 72.8),
            (54, 282.0, 0.0),
        ],
    },
    Flight {
        borg: "pl0904",
        distance: 1600.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(49, 0.0, 521.4), (56, 0.0, 540.3), (102, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0a04",
        distance: 500.0,
        wait: 0,
        attack: 0..1,
        special: 0..0,
        jump: 0..0,
        places: &[(6, 284.8, 0.0), (10, 473.3, 0.0), (18, 485.1, 0.0)],
    },
    Flight {
        borg: "pl0a06",
        distance: 1600.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[(151, 0.0, 251.3), (203, 0.0, 444.0), (307, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0a07",
        distance: 1600.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (9, 313.0, 0.0),
            (136, 598.9, 0.0),
            (213, 598.9, 288.7),
            (272, 598.9, 0.0),
        ],
    },
    Flight {
        borg: "pl0a07",
        distance: 1600.0,
        wait: 0,
        attack: 60..61,
        special: 0..0,
        jump: 0..20,
        places: &[
            (39, 0.0, 203.3),
            (69, 313.0, 90.2),
            (96, 583.3, 49.7),
            (128, 599.6, 0.0),
        ],
    },
    Flight {
        borg: "pl0a07",
        distance: 1600.0,
        wait: 0,
        attack: 0..1,
        special: 0..0,
        jump: 0..0,
        places: &[(9, 313.0, 0.0), (28, 561.2, 0.0), (52, 596.9, 0.0)],
    },
    Flight {
        borg: "pl0f01",
        distance: 300.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[(88, 0.0, 0.0), (157, 0.0, 112.3), (181, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0f01",
        distance: 350.0,
        wait: 0,
        attack: 0..0,
        special: 26..27,
        jump: 0..20,
        places: &[(22, 0.0, 50.6), (30, 0.0, 69.1), (49, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0f04",
        distance: 300.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (21, -284.0, 107.0),
            (99, -549.1, 0.0),
            (157, -549.1, 112.3),
            (181, -549.1, 0.0),
        ],
    },
    Flight {
        borg: "pl0f04",
        distance: 1600.0,
        wait: 0,
        attack: 0..151,
        special: 0..0,
        jump: 120..145,
        places: &[
            (20, -284.0, 107.0),
            (98, -549.1, 0.0),
            (157, -549.1, 112.3),
            (181, -549.1, 0.0),
        ],
    },
    Flight {
        borg: "pl0f05",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(38, 0.0, 343.2), (45, 0.0, 360.0), (81, 0.0, 0.0)],
    },
    Flight {
        borg: "pl0f06",
        distance: 300.0,
        wait: 0,
        attack: 26..27,
        special: 0..0,
        jump: 0..20,
        places: &[(41, 0.0, 354.0), (47, 0.0, 366.6), (87, 0.0, 0.0)],
    },
];

/// The launch of a tank whose target a wall keeps from being straight ahead: its turret turns as long as it can first.
const TURNED_LAUNCH: Flight = Flight {
    borg: "pl0c01",
    distance: 3782.3,
    wait: 0,
    attack: 0..0,
    special: 26..27,
    jump: 0..20,
    places: &[
        (44, -21.3, 147.2),
        (56, -39.5, 191.6),
        (63, -39.5, 177.6),
        (86, -39.5, 0.0),
    ],
};
/// How far to the side of the tank its target is.
const ASIDE: f32 = -635.0;

impl Flight {
    fn command(&self, tick: u32) -> UnitCommand {
        UnitCommand {
            attack: self.attack.contains(&tick),
            special: self.special.contains(&tick),
            jump: self.jump.contains(&tick),
            ..UnitCommand::default()
        }
    }

    /// Where it does not take its unit in time, a target that nothing touches being ahead of it and `aside`.
    fn lost(&self, library: &ContentLibrary, aside: f32) -> Vec<String> {
        let borg = self.borg.parse().expect("a valid name");
        let target = Vec3::new(aside, 0.0, self.distance);
        let way = self.way(Duel::untouched_at(library, &borg, target));
        let places = self.places.iter().filter(|&&(tick, ahead, height)| {
            let place = Vec3::new(0.0, height, ahead);
            let mut around = tick.saturating_sub(TICK_LEEWAY)..=tick + TICK_LEEWAY;
            !around.any(|tick| {
                let gap = (way[tick as usize] - place).abs();
                gap.x <= SIDE_LEEWAY && gap.y.max(gap.z) <= LEEWAY
            })
        });
        places
            .map(|(tick, ahead, height)| {
                let place = way[*tick as usize];
                format!(
                    "{} at {tick}: {place} for {ahead} ahead, {height} high",
                    self.borg
                )
            })
            .collect()
    }

    /// Where the unit is at each tick from where it starts.
    fn way(&self, mut duel: Duel) -> Vec<Vec3> {
        duel.run(self.wait, |_| UnitCommand::default());
        let start = duel.state(duel.fighter).position;
        let last = self.places.iter().map(|place| place.0).max();
        let last = last.expect("a place") + TICK_LEEWAY;
        let mut way = vec![Vec3::ZERO];
        for tick in 0..last {
            duel.run(1, |_| self.command(tick));
            way.push(duel.state(duel.fighter).position - start);
        }
        way
    }
}

#[test]
fn an_attack_takes_its_unit_where_it_must_be_at_each_tick() {
    for library in libraries() {
        let lost: Vec<_> = FLIGHTS
            .iter()
            .flat_map(|flight| flight.lost(library, 0.0))
            .collect();
        assert!(lost.is_empty(), "{lost:#?}");
    }
}

#[test]
fn a_launch_waits_for_its_turret_to_turn() {
    for library in libraries() {
        let lost = TURNED_LAUNCH.lost(library, ASIDE);
        assert!(lost.is_empty(), "{lost:#?}");
    }
}

#[test]
fn a_unit_can_move_as_soon_as_its_shot_ends() {
    for library in libraries() {
        for borg in ["pl0001", "pl0102"] {
            let borg = borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &borg, FAR);
            duel.load();
            duel.run(1, |_| attack_every(1)(0));
            assert_ne!(duel.state(duel.fighter).body.action, "idle", "{borg}");
            let stands = (0..SHOT_TICKS).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                duel.state(duel.fighter).body.action == "idle"
            });
            assert!(stands, "{borg}");
            duel.run(1, |_| push(Vec2::Y));
            assert_ne!(duel.state(duel.fighter).body.action, "idle", "{borg}");
        }
    }
}
