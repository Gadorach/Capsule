//! What is only seen of a battle comes from the disc and appears when it must.

use std::collections::{BTreeMap, BTreeSet};

use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::{Duel, attack_every};
use crate::side_step::push;
use crate::support::{WALK_TILT, libraries};

/// Distance a bullet covers in a few ticks.
const FAR: f32 = 1000.0;
/// Time a jump and what it shows take.
const JUMP_TICKS: u32 = 200;
/// Time a few shots take.
const SHOT_TICKS: u32 = 300;
/// Distance a unit strikes from.
const NEAR: f32 = 250.0;
/// Time that is enough to charge any attack.
const CHARGE_TICKS: u32 = 610;
/// Time enough for a charged attack to be over.
const LOOK_TICKS: u32 = 900;
/// Start of the names of the borgs that cast no shadow.
const SHADOWLESS_FAMILY: &str = "pl0e";
/// Starts of the names of the borgs whose projectiles are all shown: ninjas, gunmen, knights, robots, dragons and witches.
const SHOWN_FAMILIES: [&str; 6] = ["pl00", "pl01", "pl02", "pl04", "pl05", "pl09"];

/// What a unit does, and what is seen of it then.
struct Look {
    borg: &'static str,
    distance: f32,
    does: fn(u32) -> UnitCommand,
    effects: &'static [&'static str],
}

const LOOKS: &[Look] = &[
    Look {
        borg: "pl0702",
        distance: FAR,
        does: |_| UnitCommand::default(),
        effects: &["left_hand_glow", "right_hand_glow"],
    },
    Look {
        borg: "pl0401",
        distance: FAR,
        does: |_| push(Vec2::X * WALK_TILT),
        effects: &["dirt_first_step", "dirt_second_step"],
    },
    Look {
        borg: "pl0600",
        distance: FAR,
        does: |_| push(Vec2::X),
        effects: &["dash_dust"],
    },
    Look {
        borg: "pl0004",
        distance: FAR,
        does: |tick| special(tick == 0 || tick == SHOT_TICKS),
        effects: &["dash_dust", "slide_dust", "first_skid_dust", "second_skid_dust"],
    },
    Look {
        borg: "pl0c04",
        distance: FAR,
        does: |tick| special(tick < CHARGE_TICKS),
        effects: &["cannon_gathering", "cannon_darkness", "cannon_darkness_end"],
    },
    Look {
        borg: "pl0800",
        distance: FAR,
        does: |tick| special(tick == 0),
        effects: &["blade_whirl"],
    },
    Look {
        borg: "pl0a01",
        distance: NEAR,
        does: |tick| attack_every(6)(tick),
        effects: &["claw_gleam"],
    },
    Look {
        borg: "pl0200",
        distance: NEAR,
        does: |tick| UnitCommand {
            attack: tick == 1,
            ..push(if tick == 0 { Vec2::Y } else { Vec2::ZERO })
        },
        effects: &["blade_gleam"],
    },
    Look {
        borg: "pl0610",
        distance: NEAR,
        does: |tick| attack_every(6)(tick),
        effects: &["great_fist_gleam"],
    },
    // The archer hops as it shoots, the mortar is thrown back by its shot, the rider jumps with its mount, and the king
    // comes down on its wheels.
    Look {
        borg: "pl0904",
        distance: FAR,
        does: |tick| attack_every(LOOK_TICKS)(tick),
        effects: &["landing_dust"],
    },
    Look {
        borg: "pl0f04",
        distance: FAR,
        does: |tick| attack_every(LOOK_TICKS)(tick),
        effects: &["landing_dust"],
    },
    Look {
        borg: "pl0203",
        distance: FAR,
        does: |tick| UnitCommand {
            jump: tick == JUMP_TICKS,
            ..special(tick == 0)
        },
        effects: &["landing_dust"],
    },
    Look {
        borg: "pl0610",
        distance: FAR,
        does: |tick| special(tick == 0),
        effects: &["landing_dust"],
    },
];

/// Holds the button of the special attack or not.
fn special(is_held: bool) -> UnitCommand {
    UnitCommand {
        special: is_held,
        ..UnitCommand::default()
    }
}

fn duel(library: &ContentLibrary, borg: &str) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), FAR)
}

/// The names of what is seen while a unit does something.
fn shown(duel: &mut Duel, ticks: u32, command: impl Fn(u32) -> UnitCommand) -> BTreeSet<String> {
    duel.effects.clear();
    duel.run(ticks, command);
    std::mem::take(&mut duel.effects)
}

#[test]
fn every_effect_has_pieces_that_its_scene_holds() {
    for library in libraries() {
        for (id, effect) in &library.effects {
            let pieces = effect.pieces.iter().map(|piece| piece.piece);
            let pieces: Vec<_> = pieces
                .chain(effect.sprays.iter().map(|spray| spray.piece))
                .chain(effect.whirls.iter().map(|whirl| whirl.piece))
                .chain(effect.gathers.iter().map(|gather| gather.piece))
                .collect();
            assert!(!pieces.is_empty() || effect.light_fade.is_some(), "{id}");
            let Some(scene) = &effect.scene else {
                continue;
            };
            let scene = library.assets.decode::<SceneFile>(scene);
            let count = scene.expect("the scene of an effect").pieces.len();
            assert!(
                pieces.iter().all(|&piece| piece < count),
                "{id}: {pieces:?} of {count}"
            );
        }
    }
}

#[test]
fn every_projectile_has_pieces_that_its_scene_holds() {
    for library in libraries() {
        let mut counts = BTreeMap::new();
        let is_shown = |id: &str| SHOWN_FAMILIES.iter().any(|family| id.starts_with(family));
        for (id, borg) in library.borgs.iter().filter(|(id, _)| is_shown(id.as_str())) {
            let own_scene = borg.appearances.values().next();
            for (name, projectile) in &borg.projectiles {
                for piece in projectile.pieces() {
                    let scene = piece.scene.as_ref().or(own_scene).expect("a scene");
                    let count = *counts.entry(scene.clone()).or_insert_with(|| {
                        let scene = library.assets.decode::<SceneFile>(scene);
                        scene.expect("the scene of a projectile").pieces.len()
                    });
                    let last = piece.piece + piece.choices - 1;
                    assert!(last < count, "{id} {name}: {last} of {count}");
                }
            }
        }
    }
}

#[test]
fn every_borg_casts_shadows_whose_shape_is_known() {
    for library in libraries() {
        let rules = library.rules.values().next().expect("rules");
        for (id, borg) in &library.borgs {
            let casts_none = id.as_str().starts_with(SHADOWLESS_FAMILY);
            assert_eq!(borg.shadows.is_empty(), casts_none, "{id}");
            for shadow in &borg.shadows {
                assert!(
                    rules.shadows.shapes.contains_key(&shadow.shape),
                    "{id}: {shadow:?}"
                );
            }
        }
    }
}

#[test]
fn a_shot_shows_where_it_leaves_and_what_it_strikes() {
    for library in libraries() {
        let mut duel = duel(library, "pl0100");
        let shown = shown(&mut duel, SHOT_TICKS, attack_every(40));
        assert!(shown.iter().any(|name| name.starts_with("muzzle")), "{shown:?}");
        assert!(shown.iter().any(|name| name.ends_with("spark")), "{shown:?}");
    }
}

#[test]
fn what_a_unit_does_shows_the_effects_of_its_borg() {
    for library in libraries() {
        for look in LOOKS {
            let borg = look.borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &borg, look.distance);
            let shown = shown(&mut duel, LOOK_TICKS, look.does);
            let missing: Vec<_> = look
                .effects
                .iter()
                .filter(|name| !shown.contains(**name))
                .collect();
            assert!(
                missing.is_empty(),
                "{}: {missing:?} are not in {shown:?}",
                look.borg
            );
        }
    }
}

#[test]
fn a_unit_raises_dust_when_it_lands() {
    for library in libraries() {
        let mut duel = duel(library, "pl0615");
        let jump = |tick| UnitCommand {
            jump: tick == 0,
            ..UnitCommand::default()
        };
        let shown = shown(&mut duel, JUMP_TICKS, jump);
        assert_eq!(shown.into_iter().collect::<Vec<_>>(), ["landing_dust"]);
    }
}

#[test]
fn the_parts_of_a_borg_come_together_one_after_the_other() {
    for library in libraries() {
        let mut duel = duel(library, "pl0615");
        let mut seen: Vec<String> = Vec::new();
        for tick in 0..SHOT_TICKS {
            duel.run(1, |_| UnitCommand {
                special: tick == 0,
                ..UnitCommand::default()
            });
            for effect in duel.battle.effects() {
                let name = effect.id.as_str();
                if name.starts_with("join") && !seen.iter().any(|seen| seen == name) {
                    seen.push(name.to_owned());
                }
            }
        }
        assert_eq!(
            seen,
            [
                "joining_ring",
                "joining_small_ring",
                "joining_flash",
                "joined_light"
            ]
        );
        let left = duel.battle.effects().iter().map(|effect| effect.id.as_str());
        assert_eq!(left.filter(|name| name.starts_with("join")).count(), 0);
    }
}
