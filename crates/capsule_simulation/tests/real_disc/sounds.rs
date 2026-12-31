//! The units are heard when they do something, and only then.

use capsule_content::definition::audio::SoundName;
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitSound};
use glam::Vec2;
use rayon::prelude::*;

use crate::attack_start::AttackStart;
use crate::duel::{Duel, attack_every};
use crate::support::{Spawner, WALK_TILT, libraries};

/// Distance the units cannot touch each other from.
const FAR: f32 = 3000.0;
const NEAR: f32 = 150.0;
/// Ticks an attack is held for, enough for the longest charge of all.
const CHARGE_TICKS: u32 = 700;
/// Distance a charged attack is tried from.
const CHARGED_DISTANCE: f32 = 1500.0;
/// Ticks between the moment the button is let go and the one it is held again.
const RELEASED_TICKS: u32 = 10;

/// What a unit is heard doing, with the ticks.
fn heard(
    duel: &mut Duel,
    unit: UnitId,
    ticks: u32,
    command: impl Fn(u32) -> UnitCommand,
) -> Vec<(u32, UnitSound)> {
    let mut heard = Vec::new();
    for tick in 0..ticks {
        duel.run(1, |_| command(tick));
        let sounds = duel.battle.sounds().iter();
        let sounds = sounds.filter(|heard| heard.unit == Some(unit));
        heard.extend(sounds.map(|heard| (tick, heard.sound.clone())));
    }
    heard
}

/// The ticks some sound starts at.
fn moments(heard: &[(u32, UnitSound)], names: &[SoundName]) -> Vec<u32> {
    let is_one =
        |sound: &UnitSound| matches!(sound, UnitSound::Played { sound, .. } if names.contains(sound));
    let heard = heard.iter().filter(|(_, sound)| is_one(sound));
    heard.map(|(tick, _)| *tick).collect()
}

fn named(borg: &str) -> DefinitionId {
    borg.parse().expect("a valid name")
}

/// A soldier, whose jets push it when it leaves the ground.
fn soldier() -> DefinitionId {
    named("pl0615")
}

/// A ninja, who jumps with its legs.
fn ninja() -> DefinitionId {
    named("pl0000")
}

#[test]
fn a_unit_that_does_nothing_is_silent() {
    for library in libraries() {
        let mut duel = Duel::new(library, &soldier(), FAR);
        let fighter = duel.fighter;
        assert_eq!(heard(&mut duel, fighter, 120, |_| UnitCommand::default()), []);
    }
}

#[test]
fn a_running_unit_is_heard_at_each_step() {
    for library in libraries() {
        let walk = &library.borgs[&ninja()].sequences["walk"].steps[0];
        let clip = walk.clip.as_ref().expect("a clip of its walk");
        let mut duel = Duel::new(library, &ninja(), FAR);
        let fighter = duel.fighter;
        let run = |_| UnitCommand {
            stick: Vec2::Y * WALK_TILT,
            ..UnitCommand::default()
        };
        let heard = heard(&mut duel, fighter, 240, run);
        let steps: Vec<_> = clip.sounds.iter().map(|cue| cue.sound.clone()).collect();
        let steps = moments(&heard, &steps);
        println!("steps at {steps:?}");
        let last = &steps[steps.len() - 5..];
        let gaps: Vec<_> = last.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.iter().all(|gap| gap.abs_diff(gaps[0]) <= 1), "{gaps:?}");
    }
}

#[test]
fn a_jump_is_heard_once_then_its_landing() {
    for library in libraries() {
        let mut duel = Duel::new(library, &ninja(), FAR);
        let fighter = duel.fighter;
        let jump = |tick| UnitCommand {
            jump: tick < 20,
            ..UnitCommand::default()
        };
        let heard = heard(&mut duel, fighter, 180, jump);
        println!("a jump: {heard:?}");
        assert_eq!(moments(&heard, &[SoundName::Named("jump".to_owned())]).len(), 1);
        let landing = &library.borgs[&ninja()].sounds.tread;
        let landing = landing.clone().expect("a landing that is heard");
        assert_eq!(moments(&heard, &[landing]).len(), 1);
    }
}

#[test]
fn a_unit_on_jets_is_heard_as_long_as_they_burn() {
    for library in libraries() {
        let mut duel = Duel::new(library, &soldier(), FAR);
        let fighter = duel.fighter;
        let fly = |tick| UnitCommand {
            jump: tick < 60,
            ..UnitCommand::default()
        };
        let heard = heard(&mut duel, fighter, 240, fly);
        let jets = UnitSound::Held("jets".into());
        let held: Vec<_> = heard.iter().filter(|(_, sound)| *sound == jets).collect();
        let ticks: Vec<_> = held.iter().map(|(tick, _)| *tick).collect();
        println!("jets at {ticks:?}");
        assert!((40..60).contains(&ticks.len()), "{ticks:?}");
        assert!(ticks.windows(2).all(|pair| pair[1] == pair[0] + 1), "{ticks:?}");
        assert!(moments(&heard, &[SoundName::Named("jump".to_owned())]).is_empty());
    }
}

#[test]
fn hits_are_heard_apart_from_each_other() {
    for library in libraries() {
        let strikes = library.borgs[&soldier()].strikes.values();
        let names: Vec<_> = strikes
            .flat_map(|strike| strike.sounds.iter().flatten().cloned())
            .collect();
        let mut duel = Duel::new(library, &soldier(), NEAR);
        let victim = duel.victim;
        let heard = heard(&mut duel, victim, 240, attack_every(10));
        let hits = moments(&heard, &names);
        println!("hits at {hits:?}");
        assert!(!hits.is_empty());
        assert!(hits.windows(2).all(|pair| pair[1] - pair[0] >= 4), "{hits:?}");
    }
}

/// The ticks a held sound is asked for.
fn holds(heard: &[(u32, UnitSound)], name: &str) -> Vec<u32> {
    let sound = UnitSound::Held(name.into());
    let held = heard.iter().filter(|(_, other)| *other == sound);
    held.map(|(tick, _)| *tick).collect()
}

/// The names of the sounds a borg can hold by itself.
fn hums(borg: &BorgDefinition) -> Vec<String> {
    let names = borg.sounds.hums.iter().flat_map(|hum| {
        let names = [Some(&hum.sound), hum.small.as_ref(), hum.large.as_ref()];
        names.into_iter().flatten().cloned()
    });
    names.collect()
}

#[test]
fn the_borgs_that_hum_are_heard() {
    for library in libraries() {
        let noisy = library
            .borgs
            .iter()
            .filter(|(_, borg)| !borg.sounds.hums.is_empty());
        let mut count = 0;
        for (id, borg) in noisy {
            let mut duel = Duel::new(library, id, FAR);
            let fighter = duel.fighter;
            let still = heard(&mut duel, fighter, 60, |_| UnitCommand::default());
            let moving = heard(&mut duel, fighter, 240, |tick| UnitCommand {
                stick: Vec2::Y * WALK_TILT,
                jump: (150..170).contains(&tick),
                ..UnitCommand::default()
            });
            let mut fight = Duel::new(library, id, NEAR);
            let fighter = fight.fighter;
            let striking = heard(&mut fight, fighter, 120, attack_every(30));
            let count_of = |heard: &[_]| {
                hums(borg)
                    .iter()
                    .map(|name| holds(heard, name).len())
                    .sum::<usize>()
            };
            println!(
                "{id}: {:?} {} then {}, and {} in a fight",
                hums(borg),
                count_of(&still),
                count_of(&moving),
                count_of(&striking)
            );
            let count_of_all = count_of(&still) + count_of(&moving) + count_of(&striking);
            assert!(count_of_all > 10, "{id} is not heard");
            count += 1;
        }
        assert!(count > 10, "{count}");
    }
}

#[test]
fn a_bomb_is_heard_until_it_lets_itself_fall() {
    const COMING: u32 = 20;
    for library in libraries() {
        let mut duel = Duel::new(library, &named("pl0d07"), FAR);
        let bomb = duel.fighter;
        let coming = heard(&mut duel, bomb, COMING, |_| UnitCommand::default());
        assert_eq!(holds(&coming, "engine"), Vec::from_iter(0..COMING));
        let falling = heard(&mut duel, bomb, COMING, |tick| UnitCommand {
            special: tick == 0,
            ..UnitCommand::default()
        });
        assert!(holds(&falling, "engine").len() < 3, "{falling:?}");
    }
}

#[test]
fn a_weapon_is_heard_while_it_gathers() {
    for library in libraries() {
        let charged = library.borgs.iter().find(|(_, borg)| {
            let shot = borg.weapons.get("shot");
            shot.is_some_and(|weapon| weapon.is_usable && weapon.charge.is_some())
        });
        let (id, _) = charged.expect("a borg whose shot gathers");
        let mut duel = Duel::new(library, id, FAR);
        let fighter = duel.fighter;
        let heard = heard(&mut duel, fighter, 120, |tick| UnitCommand {
            attack: tick < 60,
            ..UnitCommand::default()
        });
        let ticks = holds(&heard, "charge");
        println!("{id} gathers at {ticks:?}");
        assert!((45..=50).contains(&ticks.len()), "{ticks:?}");
        assert!(ticks.windows(2).all(|pair| pair[1] == pair[0] + 1), "{ticks:?}");
    }
}

#[test]
fn a_power_is_heard_as_long_as_it_lasts() {
    const TICKS: u32 = 900;
    for library in libraries() {
        let powers = library.borgs.iter();
        let powers = powers.filter_map(|(id, borg)| Some((id, borg, borg.sounds.power.as_deref()?)));
        let mut count = 0;
        for (id, borg, sound) in powers {
            let stages = borg.plans["special"].stages.iter();
            let power = stages.filter_map(|stage| stage.start.power).next();
            let power = power.expect("an attack that gives power");
            let mut duel = Duel::new(library, id, FAR);
            let fighter = duel.fighter;
            let heard = heard(&mut duel, fighter, TICKS, |tick| UnitCommand {
                special: tick == 10,
                ..UnitCommand::default()
            });
            let ticks = holds(&heard, sound);
            println!("{id} holds {sound} for {} ticks and gets {power}", ticks.len());
            assert!(ticks.len() >= power as usize);
            assert!(ticks.windows(2).all(|pair| pair[1] == pair[0] + 1), "{ticks:?}");
            assert!(ticks.last().is_some_and(|last| last + 1 < TICKS));
            count += 1;
        }
        assert!(count > 0);
    }
}

#[test]
fn a_shot_is_heard_when_it_leaves() {
    for library in libraries() {
        let names: Vec<_> = library.borgs[&soldier()]
            .projectiles
            .values()
            .filter_map(|shot| shot.sound.clone())
            .collect();
        let mut duel = Duel::new(library, &soldier(), FAR);
        let fighter = duel.fighter;
        let (mut shots, mut sounds) = (Vec::new(), Vec::new());
        for tick in 0..240 {
            let shoot = attack_every(40);
            duel.run(1, |_| shoot(tick));
            let new = duel.battle.projectiles().iter().filter(|shot| shot.ticks == 0);
            shots.extend(new.map(|_| tick));
            let heard = duel
                .battle
                .sounds()
                .iter()
                .filter(|heard| heard.unit == Some(fighter));
            let heard: Vec<_> = heard.map(|heard| (tick, heard.sound.clone())).collect();
            sounds.extend(moments(&heard, &names));
        }
        println!("shots at {shots:?}, heard at {sounds:?}");
        assert!(!shots.is_empty());
        assert_eq!(shots, sounds);
    }
}

/// The sounds the attacks of a borg give for their stages, and the ones that they or what they shoot hold.
fn sounds_of_attacks(borg: &BorgDefinition) -> Vec<UnitSound> {
    let stages = borg.plans.values().flat_map(|plan| &plan.stages);
    let sounds = stages.flat_map(|stage| {
        let twirl = stage.twirl.as_ref().and_then(|twirl| twirl.sound.as_ref());
        let played = [
            stage.start.sound.as_ref(),
            stage.loop_sound.as_ref(),
            twirl.map(|sound| &sound.name),
        ];
        let played = played.into_iter().flatten().map(|sound| UnitSound::Played {
            sound: sound.clone(),
            is_near: false,
        });
        let held = [stage.start.held_sound.as_ref(), stage.held_sound.as_ref()];
        let held = held.into_iter().flatten();
        played.chain(held.map(|sound| UnitSound::Held(sound.to_string().into())))
    });
    let shot = borg.projectiles.values();
    let held = shot.filter_map(|shot| shot.held_sound.as_deref());
    sounds
        .chain(held.map(|sound| UnitSound::Held(sound.into())))
        .collect()
}

/// What a borg does to be heard attacking.
#[derive(Debug)]
struct Attempt {
    start: AttackStart,
    distance: f32,
    is_special: bool,
    /// Ticks the button is held for.
    held_ticks: u32,
    /// Whether the button is held again once it has been let go.
    is_held_again: bool,
}

impl Attempt {
    /// All the attempts, the simplest ones first.
    fn all() -> impl Iterator<Item = Self> {
        let at_once = [
            AttackStart::Standing,
            AttackStart::Airborne,
            AttackStart::Boosting,
            AttackStart::Stepping,
        ]
        .into_iter()
        .flat_map(|start| [600.0, FAR, NEAR].map(|distance| (start, distance, 1, false)));
        let charged = [AttackStart::Standing, AttackStart::Airborne];
        let charged = [false, true].into_iter().flat_map(move |is_held_again| {
            charged.map(|start| (start, CHARGED_DISTANCE, CHARGE_TICKS, is_held_again))
        });
        let moments = at_once.chain(charged);
        moments.flat_map(|(start, distance, held_ticks, is_held_again)| {
            [true, false].map(|is_special| Self {
                start,
                distance,
                is_special,
                held_ticks,
                is_held_again,
            })
        })
    }

    /// What is heard, with the ticks since the button.
    fn heard(&self, spawner: &mut Spawner, borg: &DefinitionId) -> Vec<(u32, UnitSound)> {
        let mut duel = Duel::with(spawner, borg, self.distance);
        duel.load();
        let fighter = duel.fighter;
        let approach = (0..200).find(|tick| {
            let command = self.start.command(*tick, duel.state(fighter));
            duel.run(1, |_| command);
            self.start.is_reached(*tick, duel.state(fighter))
        });
        if approach.is_none() {
            return Vec::new();
        }
        heard(&mut duel, fighter, self.held_ticks + 200, |tick| {
            let is_held_again = self.is_held_again && tick >= self.held_ticks + RELEASED_TICKS;
            let is_down = tick < self.held_ticks || is_held_again;
            UnitCommand {
                attack: is_down && !self.is_special,
                special: is_down && self.is_special,
                ..UnitCommand::default()
            }
        })
    }
}

/// The sounds of the attacks of a borg: when each one is heard, and those that never are.
#[derive(Debug, Default)]
struct AttackSounds {
    heard: Vec<String>,
    unheard: Vec<String>,
}

impl AttackSounds {
    /// Attacks in every way until each sound has been heard.
    fn listen(library: &ContentLibrary, id: &DefinitionId, borg: &BorgDefinition) -> Self {
        let mut spawner = Spawner::new(library);
        let mut awaited = sounds_of_attacks(borg);
        let mut sounds = Self::default();
        for attempt in Attempt::all() {
            if awaited.is_empty() {
                break;
            }
            let heard = attempt.heard(&mut spawner, id);
            awaited.retain(|sound| {
                let ticks = heard.iter().filter(|(_, other)| other == sound);
                let ticks: Vec<_> = ticks.map(|(tick, _)| *tick).collect();
                if !ticks.is_empty() {
                    let line = format!("{id} {attempt:?}: {sound:?} at {ticks:?}");
                    sounds.heard.push(line);
                }
                ticks.is_empty()
            });
        }
        let unheard = awaited.iter().map(|sound| format!("{id} {sound:?}"));
        sounds.unheard = unheard.collect();
        sounds
    }
}

#[test]
fn the_attacks_with_sounds_of_their_own_are_heard() {
    for library in libraries() {
        let borgs = library.borgs.par_iter();
        let sounds: Vec<_> = borgs
            .map(|(id, borg)| AttackSounds::listen(library, id, borg))
            .collect();
        for line in sounds.iter().flat_map(|sounds| &sounds.heard) {
            println!("{line}");
        }
        let unheard: Vec<_> = sounds.iter().flat_map(|sounds| &sounds.unheard).collect();
        assert!(unheard.is_empty(), "{unheard:?}");
    }
}

#[test]
fn a_stage_with_one_sound_of_its_own_is_heard_once() {
    for library in libraries() {
        // The routines of a borg can play the same sound at another moment.
        let without_routines = library.borgs.iter().filter(|(_, borg)| borg.routines.is_empty());
        let mut found = without_routines.filter_map(|(id, borg)| {
            let plan = borg.plans.get("special")?;
            let mut sounds = plan.stages.iter().filter_map(|stage| stage.start.sound.clone());
            let sound = sounds.next()?;
            sounds.next().is_none().then_some((id, sound))
        });
        let (id, sound) = found.next().expect("a special attack with a sound");
        let mut duel = Duel::new(library, id, FAR);
        duel.load();
        let fighter = duel.fighter;
        let heard = heard(&mut duel, fighter, 200, |tick| UnitCommand {
            special: tick == 10,
            ..UnitCommand::default()
        });
        let ticks = moments(&heard, &[sound]);
        println!("{id} is heard at {ticks:?}");
        assert_eq!(ticks.len(), 1);
        assert!(ticks[0] > 10);
    }
}

#[test]
fn what_leaves_together_is_heard_once() {
    /// The sound of the shot or of the special attack of some borgs.
    const VOLLEYS: [(&str, bool, i64); 3] = [
        ("pl0403", true, 235),
        ("pl0804", false, 162),
        ("pl080c", false, 162),
    ];
    for library in libraries() {
        for (borg, is_special, sound) in VOLLEYS {
            let mut duel = Duel::new(library, &named(borg), FAR);
            let fighter = duel.fighter;
            let heard = heard(&mut duel, fighter, 200, |tick| UnitCommand {
                attack: tick == 0 && !is_special,
                special: tick == 0 && is_special,
                ..UnitCommand::default()
            });
            assert_eq!(moments(&heard, &[SoundName::Number(sound)]).len(), 1, "{borg}");
        }
    }
}

#[test]
fn an_attack_without_ammunition_has_another_sound() {
    for library in libraries() {
        let mut count = 0;
        for (id, borg) in &library.borgs {
            let special = borg.plans.get("special");
            let mut starts = special.into_iter().flat_map(|plan| &plan.stages);
            let Some(sound) = starts.find_map(|stage| stage.start.vain_sound.clone()) else {
                continue;
            };
            for is_empty in [false, true] {
                let mut duel = if is_empty {
                    Duel::without(library, id, "special", FAR)
                } else {
                    Duel::new(library, id, FAR)
                };
                let fighter = duel.fighter;
                let heard = heard(&mut duel, fighter, 200, |tick| UnitCommand {
                    special: tick == 10,
                    ..UnitCommand::default()
                });
                let ticks = moments(&heard, std::slice::from_ref(&sound));
                println!("{id} is heard at {ticks:?}, without ammunition: {is_empty}");
                assert_eq!(ticks.len(), usize::from(is_empty), "{id}");
            }
            count += 1;
        }
        assert!(count > 0);
    }
}

#[test]
fn a_held_sound_goes_on_while_a_hit_stops_the_unit() {
    let spin = UnitSound::Held("spin".into());
    for library in libraries() {
        let mut duel = Duel::new(library, &named("pl0001"), 600.0);
        let fighter = duel.fighter;
        let mut moments = Vec::new();
        for tick in 0..200 {
            let command = UnitCommand {
                special: tick == 1,
                ..UnitCommand::default()
            };
            duel.run(1, |_| command);
            let is_heard = duel.battle.sounds().iter().any(|heard| heard.sound == spin);
            if is_heard {
                moments.push((tick, duel.state(fighter).freeze_ticks > 0));
            }
        }
        println!("{moments:?}");
        assert!(moments.iter().any(|(_, is_stopped)| *is_stopped));
        assert!(moments.windows(2).all(|pair| pair[1].0 == pair[0].0 + 1));
    }
}
