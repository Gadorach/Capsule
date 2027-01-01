use std::sync::Arc;

use capsule_content::definition::common::{DefinitionId, numbers_at};
use capsule_content::definition::effect::{EffectDefinition, EffectPiece, PieceFacing, StruckSpot};
use fastrand::Rng;
use glam::{Affine3A, Mat3, Quat, Vec3};

use super::gather::Gather;
use super::piece_turns::PieceTurns;
use super::scattered::ScatterScene;
use super::spray::Spray;
use super::turn::turned;
use super::whirl::Whirl;
use super::{EffectAnchor, EffectOrder, EffectPace, EffectPoint, EffectSight, Viewer};
use crate::battle::orientation::{pointing_along, pointing_with_height};
use crate::luck::Draw;
use crate::unit::UnitId;

const FULL_TURN: f32 = 360.0;

/// An effect that is seen in a battle.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownEffect {
    /// Its definition.
    pub id: DefinitionId,
    /// The unit that makes it, whose file can hold its pieces.
    pub maker: UnitId,
    pub(super) definition: Arc<EffectDefinition>,
    /// Moment of the colours that its pieces do not have themselves.
    frame: f32,
    pose: EffectPose,
    /// Where it was a tick ago.
    previous_pose: EffectPose,
    size: f32,
    /// This size a tick ago.
    previous_size: f32,
    pub(super) anchor: Option<EffectAnchor>,
    /// Ticks since it has appeared, at the pace of its time.
    age: f32,
    /// This age a tick ago.
    previous_age: f32,
    /// How chance has turned each copy of each piece.
    turns: Vec<Vec<PieceTurns>>,
    /// The points where some of its pieces are.
    points: Vec<EffectPoint>,
    /// These points a tick ago.
    previous_points: Vec<EffectPoint>,
    sprays: Vec<Spray>,
    gathers: Vec<Gather>,
    whirls: Vec<Whirl>,
    /// Whether nothing makes it any more, though it is only seen as long as something does.
    is_abandoned: bool,
}

/// A copy of a piece of an effect.
#[derive(Debug, Clone, Copy)]
struct PieceCopy<'a> {
    piece: &'a EffectPiece,
    turns: PieceTurns,
    /// Its position among the copies of the piece.
    position: usize,
    /// The point it is on, if it is on one.
    point: Option<EffectPoint>,
}

/// Where what an effect stays on is now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) enum Anchored {
    /// The transform of what is struck.
    Struck(Affine3A),
    /// Where its unit would make it appear.
    Made(EffectOrder),
}

/// Where an effect is and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EffectPose {
    place: Vec3,
    turn: Quat,
}

impl EffectPose {
    fn new(place: Vec3, axes: Mat3) -> Self {
        Self {
            place,
            turn: Quat::from_mat3(&axes),
        }
    }

    /// Where it is on something that is struck, `placement` being the one of this.
    fn on(spot: StruckSpot, placement: &Affine3A, contact: Vec3) -> Self {
        let centre = Vec3::from(placement.translation);
        let axis = |axis: usize| Vec3::from(placement.matrix3.col(axis)).try_normalize();
        let away = || pointing_along((contact - centre).normalize_or(Vec3::Z));
        let (height, front) = (axis(1).unwrap_or(Vec3::Y), axis(2).unwrap_or(Vec3::Z));
        match spot {
            StruckSpot::Surface => Self::new(contact, pointing_with_height(height, front)),
            StruckSpot::Away => Self::new(contact, away()),
            StruckSpot::Centre => Self::new(centre, away()),
            StruckSpot::Whole => Self::new(centre, pointing_with_height(front, height)),
        }
    }

    fn towards(self, other: Self, share: f32) -> Self {
        Self {
            place: self.place.lerp(other.place, share),
            turn: self.turn.slerp(other.turn, share),
        }
    }
}

impl ShownEffect {
    /// An effect that has just appeared.
    pub(super) fn new(
        id: DefinitionId,
        definition: Arc<EffectDefinition>,
        order: EffectOrder,
        chance: &mut Rng,
    ) -> Self {
        let mut axes = if definition.keeps_axes {
            Mat3::IDENTITY
        } else {
            order.axes
        };
        if definition.has_any_heading {
            axes *= Mat3::from_rotation_y((chance.f32() * FULL_TURN).to_radians());
        }
        let pose = EffectPose::new(order.place, axes);
        let count = definition.pieces.len();
        let chosen = (definition.shows_one && count > 0).then(|| chance.index(count));
        let turns = definition.pieces.iter().enumerate().map(|(position, piece)| {
            let copies = if chosen.is_some_and(|chosen| chosen != position) {
                0
            } else if piece.is_on_points {
                order.points.len()
            } else {
                1
            };
            (0..copies).map(|_| PieceTurns::new(piece, chance)).collect()
        });
        let mut effect = Self {
            id,
            maker: order.maker,
            frame: order.frame,
            pose,
            previous_pose: pose,
            size: if definition.keeps_size { 1.0 } else { order.size },
            previous_size: 1.0,
            anchor: order.anchor,
            age: 0.0,
            previous_age: 0.0,
            turns: turns.collect(),
            previous_points: order.points.clone(),
            points: order.points,
            sprays: vec![Spray::default(); definition.sprays.len()],
            gathers: Vec::new(),
            whirls: Vec::new(),
            is_abandoned: false,
            definition,
        };
        let gathers = effect.definition.gathers.iter();
        effect.gathers = gathers.map(|gather| Gather::new(gather, chance)).collect();
        let whirls = effect.definition.whirls.iter();
        effect.whirls = whirls.map(|whirl| Whirl::new(whirl, chance)).collect();
        effect.previous_size = effect.size;
        effect.throw(chance);
        effect
    }

    /// Its definition.
    #[must_use]
    pub fn definition(&self) -> &EffectDefinition {
        &self.definition
    }

    /// Whether something still makes it.
    pub(super) const fn is_made(&self) -> bool {
        !self.is_abandoned
    }

    /// Lets it end what it does, now that nothing makes it any more, and tells whether it still has something to do.
    pub(super) fn abandon(&mut self) -> bool {
        self.is_abandoned = true;
        !self.whirls.is_empty() || self.definition.gathers.iter().any(|gather| gather.finishes)
    }

    /// What it stays on, if it does.
    pub(in crate::battle) const fn anchor(&self) -> Option<&EffectAnchor> {
        self.anchor.as_ref()
    }

    /// Moves it to where what it stays on is.
    pub(super) fn follow(&mut self, anchored: &Anchored) {
        match (&self.anchor, anchored) {
            (Some(EffectAnchor::Struck(anchor)), Anchored::Struck(placement)) => {
                self.pose = EffectPose::on(self.definition.struck_spot, placement, anchor.contact);
            }
            (Some(EffectAnchor::Maker), Anchored::Made(order)) => {
                self.pose.place = order.place;
                self.frame = order.frame;
                if self.definition.spot.turns_with_joint && !self.definition.keeps_axes {
                    self.pose.turn = Quat::from_mat3(&order.axes);
                }
                self.size = order.size;
                self.points.clone_from(&order.points);
            }
            _ => {}
        }
    }

    /// Forgets where it was before.
    pub(super) fn settle(&mut self) {
        self.previous_pose = self.pose;
        self.previous_size = self.size;
        self.previous_points.clone_from(&self.points);
    }

    /// Goes on for a tick at some pace, and tells whether something of it is still to be seen.
    pub(super) fn advance(&mut self, pace: EffectPace, chance: &mut Rng) -> bool {
        self.previous_age = self.age;
        self.age += pace.ticks;
        self.throw(chance);
        for (turns, piece) in self.turns.iter_mut().zip(&self.definition.pieces) {
            if piece.turns_anew {
                turns.iter_mut().for_each(|turns| turns.draw(piece, chance));
            }
        }
        for (gather, definition) in self.gathers.iter_mut().zip(&self.definition.gathers) {
            gather.advance(definition, !self.is_abandoned, chance);
        }
        for (whirl, definition) in self.whirls.iter_mut().zip(&self.definition.whirls) {
            let made_turn = (!self.is_abandoned).then(|| pace.whirl_turn.unwrap_or(definition.made_turn));
            whirl.advance(definition, made_turn, chance);
        }
        let mut pieces = self.definition.pieces.iter();
        self.gathers
            .iter()
            .any(|gather| !(self.is_abandoned && gather.is_over()))
            || self
                .whirls
                .iter()
                .any(|whirl| !(self.is_abandoned && whirl.is_over()))
            || pieces.any(|piece| !self.has_ended(piece, self.age))
            || self.sprays.iter().any(|spray| !spray.is_over())
    }

    /// Whether a piece is no longer seen at some age.
    fn has_ended(&self, piece: &EffectPiece, age: f32) -> bool {
        piece.end().map_or(self.is_abandoned, |end| age >= end as f32)
    }

    /// Ends the pieces that have met the floor of the stage, whose height at a place `floor` gives.
    pub(super) fn land(&mut self, floor: &impl Fn(Vec3, f32) -> f32) {
        for (spray, definition) in self.sprays.iter_mut().zip(&self.definition.sprays) {
            spray.land(definition, (self.pose.place, self.pose.turn, self.size), floor);
        }
    }

    fn throw(&mut self, chance: &mut Rng) {
        for (spray, definition) in self.sprays.iter_mut().zip(&self.definition.sprays) {
            spray.advance(definition, self.age, chance);
        }
    }

    /// What is seen of it, `share` of a tick after the previous one.
    #[must_use]
    pub fn sights(&self, viewer: Viewer, share: f32) -> Vec<EffectSight> {
        let mut sights = Vec::new();
        self.append_sights(viewer, share, &mut sights);
        sights
    }

    /// Appends the visible pieces to a reusable buffer without allocating
    /// a separate list for each effect in a volley.
    pub fn append_sights(&self, viewer: Viewer, share: f32, sights: &mut Vec<EffectSight>) {
        let pose = self.previous_pose.towards(self.pose, share);
        let turn = if self.definition.faces_camera {
            let way = (viewer.eye - pose.place).normalize_or(Vec3::Z);
            Quat::from_mat3(&pointing_with_height(way, viewer.height))
        } else {
            pose.turn
        };
        let age = self.previous_age + (self.age - self.previous_age) * share;
        let size = self.previous_size + (self.size - self.previous_size) * share;
        for (piece, turns) in self.definition.pieces.iter().zip(&self.turns) {
            let copies = turns.iter().enumerate().map(|(position, &turns)| PieceCopy {
                piece,
                turns,
                position,
                point: piece.is_on_points.then(|| self.point(position, share)).flatten(),
            });
            sights
                .extend(copies.filter_map(|copy| self.piece(copy, (pose.place, turn, size), (viewer, age))));
        }
        let scene = ScatterScene {
            centre: pose.place,
            turn,
            size,
            team_frame: self.frame,
            viewer,
            share,
        };
        let sprays = self.sprays.iter().zip(&self.definition.sprays);
        sights.extend(sprays.flat_map(|(spray, definition)| spray.sights(definition, &scene)));
        let gathers = self.gathers.iter().zip(&self.definition.gathers);
        sights.extend(gathers.flat_map(|(gather, definition)| gather.sights(definition, &scene)));
        let whirls = self.whirls.iter().zip(&self.definition.whirls);
        sights.extend(whirls.flat_map(|(whirl, definition)| whirl.sights(definition, &scene)));
    }

    /// Where a point is at some moment since the previous tick.
    fn point(&self, position: usize, share: f32) -> Option<EffectPoint> {
        let point = self.points.get(position)?;
        let previous = self.previous_points.get(position).unwrap_or(point);
        Some(EffectPoint {
            place: previous.place.lerp(point.place, share),
            ..*point
        })
    }

    /// A copy of a piece at some age, if it is seen then.
    fn piece(
        &self,
        copy: PieceCopy<'_>,
        (place, turn, size): (Vec3, Quat, f32),
        (viewer, age): (Viewer, f32),
    ) -> Option<EffectSight> {
        let piece = copy.piece;
        if age < piece.delay as f32 || self.has_ended(piece, age) {
            return None;
        }
        let moment = age - piece.delay as f32;
        let [_, x, y, z] = numbers_at(&piece.sizes, moment).unwrap_or([1.0; 4]);
        let [_, opacity] = numbers_at(&piece.opacities, moment).unwrap_or([1.0; 2]);
        let pulse = piece
            .pulse
            .iter()
            .cycle()
            .nth(moment.max(0.0) as usize + copy.position);
        let place = copy.point.map_or(place, |point| point.place);
        let place = piece.orbit.map_or(place, |orbit| {
            let angle = |turn: f32| (orbit.start + turn * moment).to_radians();
            let rise = Vec3::Y * orbit.rise * libm::sinf(angle(orbit.rise_turn));
            place + Quat::from_rotation_y(angle(orbit.turn)) * (Vec3::from(orbit.offset) + rise) * size
        });
        let place = place + Vec3::Y * piece.rise * moment;
        let size = size * copy.point.map_or(1.0, |point| point.size);
        let stretch = Vec3::new(x, y, z) * pulse.map_or(Vec3::ONE, |beat| Vec3::from(*beat));
        let mut scale = stretch * size;
        if piece.head_start > 0.0 {
            scale = (scale + piece.head_start).min(Vec3::splat(size));
        }
        let turn = piece.facing.map_or(turn, |facing| {
            let way = (viewer.eye - place).normalize_or(Vec3::Z);
            Quat::from_mat3(&match facing {
                PieceFacing::Camera => pointing_with_height(way, Vec3::Y),
                PieceFacing::Upright => pointing_along(way.with_y(0.0).normalize_or(Vec3::Z)),
            })
        });
        let turn = turn * turned(piece.turn.into()) * turned(copy.turns.at(moment));
        let frame = piece.sway.map(|sway| sway.frame(moment)).or(piece.frame);
        Some(EffectSight {
            piece: copy
                .turns
                .chosen()
                .unwrap_or_else(|| piece.piece_of(self.frame as usize)),
            frame: frame.unwrap_or(self.frame),
            opacity,
            placement: Affine3A::from_scale_rotation_translation(scale, turn, place),
        })
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::effect::{EffectSpot, EffectSpray};

    use super::*;
    use crate::battle::effect::StruckAnchor;
    use crate::battle::strike::StruckPart;
    use crate::unit::Struck;

    const VIEWER: Viewer = Viewer {
        eye: Vec3::new(0.0, 0.0, -100.0),
        height: Vec3::Y,
    };

    fn effect(definition: EffectDefinition) -> ShownEffect {
        let order = EffectOrder {
            maker: UnitId(0),
            frame: 1.0,
            place: Vec3::X,
            axes: Mat3::IDENTITY,
            size: 2.0,
            anchor: None,
            points: Vec::new(),
        };
        let id = "flash".parse().unwrap();
        ShownEffect::new(id, Arc::new(definition), order, &mut Rng::with_seed(1))
    }

    fn piece() -> EffectPiece {
        EffectPiece {
            piece: 4,
            ticks: Some(4),
            sizes: vec![[0.0, 1.0, 1.0, 1.0], [4.0, 3.0, 1.0, 1.0]],
            opacities: vec![[0.0, 1.0], [4.0, 0.0]],
            ..EffectPiece::default()
        }
    }

    #[test]
    fn a_piece_swells_and_fades_until_its_end() {
        let mut effect = effect(EffectDefinition {
            pieces: vec![piece()],
            ..EffectDefinition::default()
        });
        let chance = &mut Rng::with_seed(1);
        assert!(effect.advance(EffectPace::of(1.0), chance) && effect.advance(EffectPace::of(1.0), chance));
        let sights = effect.sights(VIEWER, 1.0);
        assert_eq!(sights.len(), 1);
        assert_eq!(
            (sights[0].piece, sights[0].frame, sights[0].opacity),
            (4, 1.0, 0.5)
        );
        assert_eq!(sights[0].placement.matrix3.x_axis, (Vec3::X * 4.0).into());
        assert_eq!(effect.sights(VIEWER, 0.0)[0].opacity, 0.75);
        assert!(effect.advance(EffectPace::of(1.0), chance));
        assert!(!effect.advance(EffectPace::of(1.0), chance));
        assert!(effect.sights(VIEWER, 1.0).is_empty());
    }

    #[test]
    fn an_effect_lasts_until_its_last_piece_has_gone() {
        let late = EffectPiece { delay: 2, ..piece() };
        let mut effect = effect(EffectDefinition {
            pieces: vec![late],
            sprays: vec![EffectSpray {
                count: [1, 1],
                ticks: Some(8),
                distances: [100.0, 100.0],
                ..EffectSpray::default()
            }],
            ..EffectDefinition::default()
        });
        let chance = &mut Rng::with_seed(1);
        assert_eq!(effect.sights(VIEWER, 1.0).len(), 1);
        let ticks = (0..20)
            .take_while(|_| effect.advance(EffectPace::of(1.0), chance))
            .count();
        assert_eq!(ticks, 7);
    }

    #[test]
    fn chance_can_choose_one_piece_of_an_effect() {
        let effect = effect(EffectDefinition {
            shows_one: true,
            pieces: vec![piece(), EffectPiece { piece: 5, ..piece() }],
            ..EffectDefinition::default()
        });
        let sights = effect.sights(VIEWER, 1.0);
        assert_eq!(sights.len(), 1);
        assert!([4, 5].contains(&sights[0].piece));
    }

    #[test]
    fn a_piece_can_start_as_small_on_every_unit() {
        let mut effect = effect(EffectDefinition {
            pieces: vec![EffectPiece {
                head_start: 0.5,
                sizes: vec![[0.0; 4], [4.0, 1.0, 1.0, 1.0]],
                ..piece()
            }],
            ..EffectDefinition::default()
        });
        let mut widths = Vec::new();
        for _ in 0..4 {
            widths.push(effect.sights(VIEWER, 1.0)[0].placement.matrix3.x_axis.x);
            effect.advance(EffectPace::of(1.0), &mut Rng::with_seed(1));
        }
        assert_eq!(widths, [0.5, 1.0, 1.5, 2.0]);
    }

    #[test]
    fn an_effect_can_face_the_camera() {
        let effect = effect(EffectDefinition {
            faces_camera: true,
            keeps_size: true,
            pieces: vec![piece()],
            ..EffectDefinition::default()
        });
        let axes = effect.sights(VIEWER, 0.0)[0].placement.matrix3;
        assert!(axes.z_axis.z < -0.99 && axes.y_axis.y > 0.99, "{axes}");
    }

    #[test]
    fn an_effect_takes_the_size_of_the_unit_it_stays_on() {
        let mut effect = effect(EffectDefinition {
            pieces: vec![EffectPiece {
                sizes: Vec::new(),
                pulse: vec![[0.5, 1.0, 1.0], [1.0; 3]],
                ..piece()
            }],
            ..EffectDefinition::default()
        });
        effect.anchor = Some(EffectAnchor::Maker);
        effect.settle();
        effect.follow(&Anchored::Made(EffectOrder {
            maker: UnitId(0),
            frame: 1.0,
            place: Vec3::Y,
            axes: Mat3::IDENTITY,
            size: 4.0,
            anchor: effect.anchor.clone(),
            points: Vec::new(),
        }));
        let size = |effect: &ShownEffect, share| effect.sights(VIEWER, share)[0].placement.matrix3.x_axis.x;
        assert_eq!(
            (size(&effect, 0.0), size(&effect, 0.5), size(&effect, 1.0)),
            (1.0, 1.5, 2.0)
        );
        assert!(effect.advance(EffectPace::of(1.0), &mut Rng::with_seed(1)));
        assert_eq!(size(&effect, 1.0), 4.0);
    }

    #[test]
    fn an_effect_turns_with_the_joint_it_stays_on_while_its_pieces_rise() {
        let mut effect = effect(EffectDefinition {
            spot: EffectSpot {
                turns_with_joint: true,
                ..EffectSpot::default()
            },
            pieces: vec![EffectPiece { rise: 4.0, ..piece() }],
            ..EffectDefinition::default()
        });
        effect.anchor = Some(EffectAnchor::Maker);
        effect.follow(&Anchored::Made(EffectOrder {
            maker: UnitId(0),
            frame: 1.0,
            place: Vec3::X,
            axes: Mat3::from_rotation_y(90.0_f32.to_radians()),
            size: 1.0,
            anchor: effect.anchor.clone(),
            points: Vec::new(),
        }));
        assert!(effect.advance(EffectPace::of(2.0), &mut Rng::with_seed(1)));
        let placement = effect.sights(VIEWER, 1.0)[0].placement;
        assert_eq!(placement.translation, Vec3::new(1.0, 8.0, 0.0).into());
        assert!(placement.matrix3.z_axis.x > 0.9, "{placement}");
    }

    #[test]
    fn an_effect_follows_what_is_struck() {
        let contact = Vec3::new(0.0, 0.0, 10.0);
        let mut effect = effect(EffectDefinition {
            struck_spot: StruckSpot::Centre,
            pieces: vec![piece()],
            ..EffectDefinition::default()
        });
        effect.anchor = Some(EffectAnchor::Struck(StruckAnchor {
            struck: Struck::Thing(1),
            spot: StruckPart::Joint(None),
            contact,
        }));
        let place = Affine3A::from_translation(Vec3::new(0.0, 0.0, 30.0));
        effect.follow(&Anchored::Struck(place));
        effect.settle();
        let placement = effect.sights(VIEWER, 0.5)[0].placement;
        assert_eq!(placement.translation, Vec3::new(0.0, 0.0, 30.0).into());
        assert!(placement.matrix3.z_axis.z < 0.0);
    }
}
