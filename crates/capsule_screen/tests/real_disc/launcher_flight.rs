//! The way from the room of the launcher to the two borgs that fight before the title.

use capsule_model::scene::CameraMoment;
use capsule_screen::board::{ModelSource, Shared};
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use glam::Vec3;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, shelves};

const LAUNCHER: &str = "launcher_room";
const OPENING: &str = "opening";
/// Argument that starts from the room of the launcher.
const FOLLOWS_LAUNCHER: &str = "follows_launcher";
/// Ticks the logo of the launcher takes to leave.
const DEPARTURE: usize = 20;
/// Ticks of the way of the camera.
const FLIGHT: usize = 60;
/// Ticks the camera then stays on the window at least.
const SHOT: usize = 30;
/// Farthest from each other that two cameras that show the same are.
const TOLERANCE: f32 = 0.01;

fn opening(shelf: &SceneShelf) -> ScreenRun {
    let arguments = Map::from([(FOLLOWS_LAUNCHER.into(), Dynamic::TRUE)]);
    ScreenRun::open(shelf, OPENING, &SavedData::default(), arguments)
}

fn camera(run: &ScreenRun) -> CameraMoment {
    run.player().read_board(|board| {
        let layer = board.layers.first().expect("a layer").lock();
        layer.camera.moment().expect("a camera")
    })
}

fn is_same(first: &CameraMoment, second: &CameraMoment) -> bool {
    first.eye.abs_diff_eq(second.eye, TOLERANCE)
        && first.focus.abs_diff_eq(second.focus, TOLERANCE)
        && (first.field_of_view - second.field_of_view).abs() < TOLERANCE
}

/// The visible pieces of the room, which is the first layer, with their places.
fn room(run: &ScreenRun) -> Vec<(ModelSource, usize, Vec3)> {
    run.player().read_board(|board| {
        let layer = board.layers.first().expect("a layer").lock();
        let actors = layer.actors.iter().map(Shared::lock);
        actors
            .filter(|actor| actor.is_visible)
            .map(|actor| (actor.source.clone(), actor.piece, actor.place()))
            .collect()
    })
}

#[test]
fn the_opening_starts_on_what_the_launcher_shows() {
    for shelf in shelves() {
        let mut launcher = ScreenRun::open(shelf, LAUNCHER, &SavedData::default(), Map::new());
        launcher.wait(1);
        launcher.press(ScreenButton::Start);
        launcher.wait(DEPARTURE);
        assert!(launcher.request.is_none());
        let opening = opening(shelf);
        assert!(is_same(&camera(&launcher), &camera(&opening)));
        assert_eq!(room(&launcher), room(&opening));
    }
}

#[test]
fn the_camera_goes_to_the_window_then_the_borgs_come() {
    for shelf in shelves() {
        let mut run = opening(shelf);
        let desk = room(&run).len();
        let start = camera(&run);
        run.wait(FLIGHT / 2);
        let middle = camera(&run);
        run.wait(FLIGHT / 2);
        let end = camera(&run);
        assert!(!is_same(&start, &middle) && !is_same(&middle, &end));
        let half = start.eye.lerp(end.eye, 0.5);
        assert!(half.abs_diff_eq(middle.eye, TOLERANCE), "{middle:?}");
        run.wait(1);
        assert!(
            is_same(&end, &camera(&run)),
            "the shot starts where the flight ends"
        );
        assert!(
            room(&run).len() > desk,
            "the logo of the disc is back on the desk"
        );
        run.wait(SHOT);
        assert!(run.request.is_none());
        let has_come = (0..FLIGHT).any(|_| {
            run.wait(1);
            run.read_visible_borgs(|_| ()).len() == 2
        });
        assert!(has_come);
    }
}

#[test]
fn the_player_leaves_during_the_flight() {
    for shelf in shelves() {
        let mut run = opening(shelf);
        run.wait(1);
        run.press(ScreenButton::Start);
        assert!(run.request.is_some());
    }
}
