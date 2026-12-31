//! What a weapon that gathers shows around its unit.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Viewer;
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::Duel;
use crate::support::libraries;

const FAR: f32 = 1000.0;
/// Time that is enough to charge the first weapon of these borgs and see all its colours twice.
const GATHER_TICKS: u32 = 400;
/// Ticks each streak lasts, and those between two of them.
const STREAK_TICKS: u32 = 20;
const STREAK_PAUSE: usize = 5;
/// Ticks of the loop of the colours.
const COLOUR_TICKS: usize = 50;
const STREAKS: &str = "shot_charge";

/// The moments of the colours of the streaks that are seen now, and their sizes.
fn streaks(duel: &Duel) -> Vec<(f32, f32)> {
    let viewer = Viewer {
        eye: Vec3::Z * FAR,
        height: Vec3::Y,
    };
    let effects = duel.battle.effects().iter();
    let effects = effects.filter(|effect| effect.maker == duel.fighter && effect.id.as_str() == STREAKS);
    let sights = effects.flat_map(|effect| effect.sights(viewer, 1.0));
    let of_sights = sights.map(|sight| (sight.frame, sight.placement.matrix3.y_axis.length()));
    of_sights.collect()
}

fn attack(is_held: bool) -> UnitCommand {
    UnitCommand {
        attack: is_held,
        ..UnitCommand::default()
    }
}

fn trunk(library: &ContentLibrary, borg: &str) -> Option<usize> {
    let borg: DefinitionId = borg.parse().expect("a valid name");
    library.borgs[&borg].body.trunk_joint
}

#[test]
fn a_weapon_that_gathers_shows_streaks_that_take_all_the_colours_once_it_is_ready() {
    for library in libraries() {
        for borg in ["pl0103", "pl0615"] {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), FAR);
            let seen: Vec<_> = (0..GATHER_TICKS)
                .map(|_| {
                    duel.run(1, |_| attack(true));
                    streaks(&duel)
                })
                .collect();
            let first = seen.iter().position(|streaks| !streaks.is_empty());
            let first = first.expect("streaks around the unit");
            let after = |ticks: usize| seen[first + ticks].len();
            assert_eq!(
                [after(0), after(STREAK_PAUSE), after(2 * STREAK_PAUSE)],
                [1, 2, 3],
                "{borg}"
            );

            let ready = seen
                .iter()
                .position(|streaks| streaks.iter().any(|(frame, _)| *frame > 0.0));
            let ready = ready.expect("a weapon that is ready");
            assert!(ready > first + STREAK_TICKS as usize, "{borg}: {first} {ready}");
            let colours: Vec<_> = seen[ready..].iter().map(|streaks| streaks[0].0).collect();
            let is_shared =
                |streaks: &Vec<(f32, f32)>| streaks.iter().all(|(frame, _)| *frame == streaks[0].0);
            assert!(seen[ready..].iter().all(is_shared), "{borg}");
            assert!((colours[0] - 1.1).abs() < 1e-3 && (colours[COLOUR_TICKS - 1] - 6.0).abs() < 1e-3);
            assert_eq!(colours[0], colours[COLOUR_TICKS]);

            let sizes = seen[ready].iter().map(|(_, size)| *size);
            assert!(
                sizes.clone().is_sorted(),
                "the oldest streak is the smallest: {borg}"
            );
            assert!(
                sizes.fold(0.0, f32::max)
                    <= duel.state(duel.fighter).size
                        * library.borgs[&borg.parse().expect("a valid name")].body.bulk
            );

            duel.run(STREAK_TICKS, |_| attack(false));
            assert_eq!(streaks(&duel), [], "{borg}");
        }
    }
}

#[test]
fn the_streaks_are_around_the_trunk_of_each_kind_of_borg() {
    for library in libraries() {
        let joints = ["pl0100", "pl0500", "pl0c00", "pl0f00"].map(|borg| trunk(library, borg));
        assert_eq!(joints, [Some(3), Some(2), Some(1), Some(1)]);
    }
}
