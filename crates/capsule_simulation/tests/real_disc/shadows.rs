//! What the shadows of the units lie on, and when there are none.

use capsule_content::library::ContentLibrary;
use capsule_simulation::arena::FloorPoint;
use capsule_simulation::battle::{Battle, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::Vec3;

use crate::duel::Duel;
use crate::edges::ledge;
use crate::support::{battle_in, libraries, spawn};

const SOLDIER: &str = "pl0615";
/// A borg that walks, with a flat top.
const GIANT: &str = "pl0401";
/// Heights above the giant the soldier falls from, and beside it.
const FALL: f32 = 400.0;
const ASIDE: f32 = 3000.0;
/// Ticks enough for a borg to have appeared, while the soldier still falls.
const ARRIVAL_TICKS: u32 = 12;
const LANDING_TICKS: u32 = 240;
/// Ticks enough for an attack to end.
const ATTACK_TICKS: u32 = 600;

/// A giant that stands still and a soldier in the air, `aside` from it.
fn giant_under_soldier(library: &ContentLibrary, aside: f32) -> (Battle, [UnitId; 2]) {
    let mut battle = battle_in(library, ledge([0.0; 2]));
    let [giant, soldier] = [GIANT, SOLDIER].map(|borg| borg.parse().expect("a valid name"));
    let giant = spawn(library, &mut battle, &giant);
    let (team, place) = (giant.team, giant.position);
    let giant = battle.spawn(giant).expect("a borg that starts");
    run(&mut battle, LANDING_TICKS);
    let height = battle.unit(giant).expect("the giant").profile().borg.body.height;
    let soldier = UnitSpawn {
        position: place + Vec3::new(aside, height + FALL, 0.0),
        team,
        ..spawn(library, &mut battle, &soldier)
    };
    let soldier = battle.spawn(soldier).expect("a borg that starts");
    (battle, [giant, soldier])
}

fn run(battle: &mut Battle, ticks: u32) {
    for _ in 0..ticks {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
}

fn state(battle: &Battle, unit: UnitId) -> &UnitState {
    battle.unit(unit).expect("a unit").state()
}

/// What the shadow under the middle of a unit lies on.
fn shaded(battle: &Battle, unit: UnitId) -> FloorPoint {
    let ground = battle.shadow_ground(unit).expect("a unit");
    ground.under(state(battle, unit).position)
}

#[test]
fn the_shadow_of_a_borg_over_another_one_lies_on_it() {
    for library in libraries() {
        let (mut battle, [giant, soldier]) = giant_under_soldier(library, 0.0);
        run(&mut battle, ARRIVAL_TICKS);
        assert!(!state(&battle, soldier).grounded);
        let floor = state(&battle, giant).position.y;
        let over = shaded(&battle, soldier);
        assert!(over.height > floor + 1.0, "{over:?} {floor}");
        assert!(over.height < state(&battle, soldier).position.y);
        assert_eq!(over.normal, Vec3::Y);
        // The one of the giant is under it.
        assert!((shaded(&battle, giant).height - floor).abs() < 1.0);

        // It stays on the giant once the soldier stands there.
        run(&mut battle, LANDING_TICKS);
        assert!(state(&battle, soldier).stands_on_unit());
        let under = shaded(&battle, soldier).height;
        let feet = state(&battle, soldier).position.y;
        assert!(
            under > floor + 1.0 && (under - feet).abs() < FALL / 4.0,
            "{under} {feet}"
        );
    }
}

#[test]
fn the_shadow_of_a_borg_beside_another_one_lies_on_the_floor() {
    for library in libraries() {
        let (mut battle, [giant, soldier]) = giant_under_soldier(library, ASIDE);
        run(&mut battle, ARRIVAL_TICKS);
        let place = state(&battle, soldier).position;
        let floor = battle.arena().floor_at(place.x, place.z, place.y);
        assert_eq!(shaded(&battle, soldier), floor);
        assert!(floor.height <= state(&battle, giant).position.y + 1.0);
    }
}

#[test]
fn a_ghost_in_pieces_and_a_singer_in_the_air_have_no_shadow() {
    const FAR: f32 = 900.0;
    for library in libraries() {
        // The last one throws its weapon as the first one does, and keeps its shadow.
        for (borg, loses_shadow) in [("pl0202", true), ("pl0904", true), ("pl020b", false)] {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), FAR);
            assert!(duel.state(duel.fighter).has_shadows(), "{borg}");
            let [mut hidden, mut in_special] = [0; 2];
            for tick in 0..ATTACK_TICKS {
                duel.run(1, |_| UnitCommand {
                    special: tick == 0,
                    ..UnitCommand::default()
                });
                in_special += u32::from(duel.state(duel.fighter).body.role.as_str().starts_with("special"));
                hidden += u32::from(!duel.state(duel.fighter).has_shadows());
            }
            assert!(in_special > 10, "{borg}: {in_special}");
            let is_brief = hidden > 10 && hidden < ATTACK_TICKS / 2;
            assert!(
                is_brief == loses_shadow && (hidden == 0) != loses_shadow,
                "{borg}: {hidden}"
            );
            assert!(duel.state(duel.fighter).has_shadows(), "{borg}");
        }
    }
}
