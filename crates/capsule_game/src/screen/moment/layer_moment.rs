use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use capsule_content::definition::LetterColour;
use capsule_content::definition::contents::LayerPlace;
use capsule_model::light::{Fog, SceneLight};
use capsule_model::motion::ViewStride;
use capsule_model::scene::{CameraMoment, ScreenPart};
use capsule_render::scene::{CameraView, Lighting, SceneInstance, TranslucentOrder};
use capsule_screen::board::TextStance;
use capsule_screen::board::added::ShownLayer;
use glam::{Affine3A, Vec4};

use super::actor_reader::actor_moments;
use super::piece_moment::{PieceKey, PieceMoment};
use super::text_reader::letter_moments;
use super::{Reading, flat_view, seen_from};

/// Largest turn of the picture between two ticks that is a movement, in radians.
const SMOOTH_ROLL: f32 = FRAC_PI_2;

/// What a layer shows after a tick.
#[derive(Debug, Clone)]
pub struct LayerMoment {
    /// Address of the layer.
    key: usize,
    /// Which one it is.
    pub(in crate::screen) place: LayerPlace,
    /// Part of the screen it is drawn on.
    pub(in crate::screen) part: ScreenPart,
    /// Whether what it shows is made for a picture of its own.
    pub(in crate::screen) is_alone: bool,
    /// Colour and opacity of what covers the previous layers, under this one.
    shade: Vec4,
    /// Where it is seen from, or nothing when it is flat.
    camera: Option<CameraMoment>,
    /// Movement of the camera.
    stride: ViewStride,
    lights: Vec<SceneLight>,
    /// The haze.
    pub(in crate::screen) fog: Option<Fog>,
    /// In which order the surfaces that let see through them are drawn.
    pub(in crate::screen) order: TranslucentOrder,
    /// The actors and the texts among them.
    pieces: Vec<PieceMoment>,
    /// The letters of the texts over the actors.
    letters: Vec<PieceMoment>,
    /// How many times everything was taken away from it.
    clearings: u32,
    /// Position of the same layer before the last tick, or nothing when it has just appeared.
    origin: Option<usize>,
}

impl LayerMoment {
    /// Reads a layer, or gives nothing when it is hidden.
    pub(super) fn read(shown: &ShownLayer, palette: &[LetterColour], reading: Reading) -> Option<Self> {
        let layer = shown.layer.lock();
        if !layer.is_visible {
            return None;
        }
        let camera = layer.camera.moment();
        let view = Affine3A::from_mat4(
            camera
                .as_ref()
                .map_or_else(|| flat_view(layer.part), seen_from)
                .view(),
        );
        let fitting = layer.fitting;
        let written = |stands: fn(TextStance) -> bool| {
            let texts = layer.texts.iter();
            texts.flat_map(move |text| letter_moments(text, stands, palette, reading.models, fitting))
        };
        let actors = shown.actors(&layer.actors).into_iter();
        let actors = actors.flat_map(|actor| actor_moments(&actor, reading, &view, &layer));
        Some(Self {
            key: shown.layer.address(),
            place: shown.place.clone(),
            part: layer.part,
            is_alone: layer.is_alone,
            shade: layer.shade,
            camera,
            stride: ViewStride::default(),
            lights: layer
                .lights
                .as_ref()
                .map_or_else(Vec::new, |scene| layer.light_change.apply(&scene.model.lights)),
            fog: layer
                .haze
                .as_ref()
                .or(layer.lights.as_ref())
                .filter(|_| layer.has_haze)
                .and_then(|scene| scene.model.fog),
            order: if layer.is_in_turn {
                TranslucentOrder::InTurn
            } else if layer.is_sorted {
                TranslucentOrder::FarthestFirst
            } else {
                TranslucentOrder::AsListed
            },
            pieces: actors
                .chain(written(|stance| stance != TextStance::Flat))
                .collect(),
            letters: written(|stance| stance == TextStance::Flat).collect(),
            clearings: layer.clearings,
            origin: None,
        })
    }

    /// Tells how the layer has come from what the screen showed before the last tick.
    pub(super) fn follow(&mut self, before: &[Self]) {
        let origin = before.iter().position(|layer| layer.key == self.key);
        let Some(before) = origin.and_then(|origin| before.get(origin)) else {
            return;
        };
        if let (Some(camera), Some(previous)) = (&self.camera, &before.camera) {
            let places = [previous, camera].map(|camera| [camera.eye, camera.focus]);
            self.stride = before.stride.next(places[0], places[1]);
            // Nothing is between two different views.
            if self.stride.is_cut() || (camera.roll - previous.roll).abs() > SMOOTH_ROLL {
                return;
            }
        } else if self.camera.is_some() != before.camera.is_some() {
            return;
        }
        self.origin = origin;
        // The pieces that have replaced all the others can be at the addresses of some of them.
        if self.clearings != before.clearings {
            return;
        }
        follow_pieces(&mut self.pieces, &before.pieces, self.camera.as_ref());
        follow_pieces(&mut self.letters, &before.letters, None);
    }

    fn before<'a>(&self, before: &'a [Self]) -> Option<&'a Self> {
        before.get(self.origin?)
    }

    /// Where the layer is seen from between the last two ticks.
    pub(in crate::screen) fn view(&self, before: &[Self], share: f32) -> CameraView {
        let Some(camera) = &self.camera else {
            return flat_view(self.part);
        };
        let previous = self.before(before).and_then(|before| before.camera.as_ref());
        previous.map_or_else(
            || seen_from(camera),
            |previous| seen_from(&previous.towards(camera, share)),
        )
    }

    /// What covers the previous layers between the last two ticks, if anything does.
    pub(in crate::screen) fn shade(&self, before: &[Self], share: f32) -> Option<Vec4> {
        let previous = self.before(before).map_or(self.shade, |before| before.shade);
        let shade = previous.lerp(self.shade, share);
        (shade.w > 0.0).then_some(shade)
    }

    /// The lights between the last two ticks.
    pub(in crate::screen) fn lighting(&self, before: &[Self], share: f32) -> Lighting {
        let previous = self.before(before).map_or(&self.lights, |before| &before.lights);
        let mut lights = self.lights.clone();
        for (light, previous) in lights.iter_mut().zip(previous) {
            light.colour = previous.colour.lerp(light.colour, share);
        }
        Lighting::new(&lights)
    }

    /// The actors, and the texts among them, between the last two ticks.
    pub(in crate::screen) fn pieces(&self, before: &[Self], share: f32) -> Vec<SceneInstance<'_>> {
        let before = self.before(before).map_or(&[][..], |before| &before.pieces);
        self.pieces
            .iter()
            .map(|piece| piece.instance(before, share))
            .collect()
    }

    /// The letters over the actors, between the last two ticks.
    pub(in crate::screen) fn letters(&self, before: &[Self], share: f32) -> Vec<SceneInstance<'_>> {
        let before = self.before(before).map_or(&[][..], |before| &before.letters);
        self.letters
            .iter()
            .map(|letter| letter.instance(before, share))
            .collect()
    }
}

/// Finds each piece among those before the last tick.
///
/// A piece whose holder is new continues the one that was at the same position, when that one is gone: some scripts
/// write their texts again at every tick.
fn follow_pieces(pieces: &mut [PieceMoment], before: &[PieceMoment], camera: Option<&CameraMoment>) {
    let known: HashMap<PieceKey, usize> = before.iter().map(|piece| piece.key).zip(0..).collect();
    let present: HashSet<PieceKey> = pieces.iter().map(|piece| piece.key).collect();
    for (index, piece) in pieces.iter_mut().enumerate() {
        let origin = known.get(&piece.key).copied().or_else(|| {
            let replaced = before.get(index)?;
            (!present.contains(&replaced.key)).then_some(index)
        });
        let origin = origin.and_then(|origin| Some((origin, before.get(origin)?)));
        if let Some((origin, before)) = origin.filter(|(_, before)| piece.is_like(before)) {
            piece.follow(origin, before, camera);
        }
    }
}
