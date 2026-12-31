use capsule_content::definition::contents::LayerPlace;
use capsule_model::scene::{CameraMoment, ScreenPart};
use capsule_modelling::view::Bounds;
use capsule_screen::board::ScreenBoard;
use glam::Affine3A;

use super::layer_space::camera_pose;
use super::{LayerFrame, LayerSpace, MainLayer, SpaceLayer, SpacePiece, SpaceScreen};
use crate::screen::moment::{ReadActor, Reading, flat_view, read_actors, seen_from};

/// Parts that the middle of a sorted list makes of it.
const HALVES: usize = 2;

/// What it takes to put a layer in the world of a screen.
#[derive(Debug, Clone, Copy)]
struct LayerCameraPlace {
    /// Its camera, or nothing when it is flat.
    camera: Option<CameraMoment>,
    /// The part of the screen it is drawn on.
    part: ScreenPart,
}

/// The world of a layer of a screen, in which each other one has its space.
#[derive(Debug, Clone, Copy)]
struct WorldOfLayer {
    main: LayerCameraPlace,
    /// Where the picture of the player is.
    hung: LayerFrame,
}

impl WorldOfLayer {
    fn space(&self, layer: LayerCameraPlace, is_main: bool) -> LayerSpace {
        LayerSpace::new(
            [self.main.camera.as_ref(), layer.camera.as_ref()],
            [self.main.part, layer.part],
            (!is_main).then_some(self.hung),
        )
    }
}

/// Position of the layer whose world is the one of the screen: the one that is asked for, or else the first one the
/// player sees through a camera.
fn main_layer(layers: &[(&LayerPlace, bool, LayerCameraPlace)], main: Option<&LayerPlace>) -> Option<usize> {
    let asked = layers.iter().position(|(place, ..)| Some(*place) == main);
    let through = |is_shown: bool, has_camera: bool| {
        layers.iter().position(|(_, is_visible, layer)| {
            (*is_visible || !is_shown) && (layer.camera.is_some() || !has_camera)
        })
    };
    asked
        .or_else(|| through(true, true))
        .or_else(|| through(true, false))
        .or_else(|| through(false, false))
}

/// Reads where everything of a screen is in the world of one of its layers.
pub(in crate::screen) fn read_space(
    board: &ScreenBoard,
    reading: Reading,
    main: Option<&MainLayer>,
) -> SpaceScreen {
    let shown = board.shown_layers();
    let cameras = shown.iter().map(|shown| {
        let layer = shown.layer.lock();
        let camera = LayerCameraPlace {
            camera: layer.camera.moment(),
            part: layer.part,
        };
        (&shown.place, layer.is_visible, camera)
    });
    let cameras: Vec<_> = cameras.collect();
    let Some(position) = main_layer(&cameras, main.map(|main| &main.place)) else {
        return SpaceScreen::default();
    };
    let (place, _, seen) = &cameras[position];
    let usual = LayerFrame::of(seen.camera.as_ref(), seen.part);
    let known = main
        .filter(|main| main.place == **place)
        .map(|main| main.distance);
    let distance = known.or_else(|| {
        let layer = shown[position].layer.lock();
        let view = Affine3A::from_mat4(seen_from(seen.camera.as_ref()?).view());
        let actors = read_actors(&shown[position].actors(&layer.actors), reading, &view, &layer);
        usual_distance(&actors, &view)
    });
    let world = WorldOfLayer {
        main: *seen,
        hung: usual.at(distance.unwrap_or(usual.distance)),
    };
    let main = position;
    let layers = shown.iter().zip(&cameras).enumerate();
    let layers = layers.map(|(position, (shown, (place, is_visible, camera)))| {
        let layer = shown.layer.lock();
        let space = world.space(*camera, position == main);
        let own = camera.camera.as_ref();
        let flat = LayerCameraPlace {
            camera: None,
            ..*camera
        };
        let view = own.map_or_else(|| flat_view(layer.part), seen_from);
        let view = Affine3A::from_mat4(view.view());
        let actors = read_actors(&shown.actors(&layer.actors), reading, &view, &layer);
        let pieces = actors.into_iter().map(|read| space_piece(&read, &space));
        SpaceLayer {
            place: (*place).clone(),
            is_visible: *is_visible,
            space,
            flat_space: if own.is_some() {
                world.space(flat, false)
            } else {
                space
            },
            has_camera: own.is_some(),
            frame: if position == main {
                world.hung
            } else {
                LayerFrame::of(own, layer.part)
            },
            camera: space.pose() * camera_pose(own, layer.part),
            pieces: pieces.collect(),
        }
    });
    SpaceScreen {
        layers: layers.collect(),
        main: Some(MainLayer {
            place: shown[main].place.clone(),
            distance: world.hung.distance,
        }),
    }
}

/// The distance to the camera around which the pieces of a layer are, if it shows any before it.
fn usual_distance(actors: &[ReadActor], view: &Affine3A) -> Option<f32> {
    let distances = actors.iter().filter(|read| read.is_opaque()).filter_map(|read| {
        let places = read.triangles(|place, _| Some(view.transform_point3(place)));
        let bounds = Bounds::of(places.into_iter().flatten())?;
        Some(-bounds.centre().z)
    });
    let mut distances: Vec<_> = distances.filter(|distance| *distance > 0.0).collect();
    distances.sort_by(f32::total_cmp);
    distances.get(distances.len() / HALVES).copied()
}

/// Where a piece of a layer is in the world.
fn space_piece(read: &ReadActor, space: &LayerSpace) -> SpacePiece {
    let root = read.root();
    SpacePiece {
        piece: read.piece.clone(),
        triangles: read.triangles(|place, _| Some(space.place(place))),
        pivot: space.place(root.translation.into()),
        is_opaque: read.is_opaque(),
        root,
    }
}
