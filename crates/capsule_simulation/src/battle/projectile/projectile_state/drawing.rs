use std::sync::Arc;

use capsule_content::definition::borg::combat::{
    BeamDefinition, LinkDefinition, ProjectileDefinition, ProjectilePiece,
};
use capsule_content::definition::jet::JetFlame;
use capsule_content::definition::trail::TrailDefinition;
use capsule_model::trail::TrailCarrier;
use glam::{Affine3A, Quat, Vec3};

use super::{Projectile, placement_at};
use crate::battle::flame_place;
use crate::battle::projectile::afterglow::Afterglow;
use crate::battle::projectile::beam_shape::BeamShape;
use crate::battle::projectile::projectile_look::ProjectileLook;
use crate::battle::projectile::shown_piece::{PieceSetting, ShownPiece};

/// Places a line without any bend goes through.
const SHORTEST_LINE: usize = 2;

/// What shows a projectile.
impl Projectile {
    /// The pieces that show it, `share` of a tick after the previous one.
    pub fn pieces(&self, share: f32) -> impl Iterator<Item = ShownPiece<'_>> {
        let own = self.own_settings(share);
        let own = own.flat_map(|(piece, setting)| setting.show(piece));
        own.chain(self.running_pieces(share))
    }

    /// The pieces that show it once each and how they are, `share` of a tick after the previous one.
    fn own_settings(&self, share: f32) -> impl Iterator<Item = (&ProjectilePiece, PieceSetting)> {
        let look = self.previous_look.towards(&self.look, share);
        let width = self.previous_shape.towards(&self.shape, share).width;
        let place = self.previous.lerp(self.position, share);
        let tail = self
            .tail
            .map(|tail| self.previous_tail.unwrap_or(tail).lerp(tail, share));
        let end = self.ray.as_ref().map(|ray| ray.previous_tip.lerp(ray.tip, share));
        let line = end.map(|end| (place, end)).or_else(|| Some((tail?, place)));
        let reach = line.map(|(start, end)| {
            if width > 0.0 {
                start.distance(end) / width
            } else {
                0.0
            }
        });
        let age = self.age() as f32 + share;
        let setting = PieceSetting {
            placement: self.placement_between(share),
            growth: width / self.scale,
            stretch: look.stretch,
            opacity: look.opacity,
            age,
            spun: look.spun.unwrap_or(age),
            reach,
            seed: self.seed,
            turn: Quat::IDENTITY,
            moment: None,
        };
        let moved = |start: Vec3, way: Vec3| PieceSetting {
            placement: self.placement_along(start, way, width),
            ..setting
        };
        let at_tail = tail.map(|tail| moved(tail, self.direction));
        let along = tail.map(|tail| moved(tail, place - tail));
        let pieces = self
            .definition()
            .into_iter()
            .flat_map(ProjectileDefinition::named_pieces);
        pieces.filter_map(move |(name, piece)| {
            let state = self.pieces.between(&self.previous_pieces, name, share);
            let elsewhere = if piece.is_at_tail {
                at_tail
            } else {
                along.filter(|_| piece.reaches.is_some())
            };
            let setting = elsewhere.unwrap_or(setting).changed_by(&state, width);
            (!state.is_hidden).then_some((piece, setting))
        })
    }

    /// What runs along its line, `share` of a tick after the previous one.
    fn running_pieces(&self, share: f32) -> impl Iterator<Item = ShownPiece<'_>> {
        let width = self.previous_shape.towards(&self.shape, share).width;
        let opacity = self.previous_look.towards(&self.look, share).opacity;
        let runners = self
            .definition()
            .and_then(|definition| definition.runners.as_ref());
        let line = self.runner_line(share);
        runners.zip(line).into_iter().flat_map(move |(definition, line)| {
            let (start, end) = if definition.goes_back {
                (line.1, line.0)
            } else {
                line
            };
            let way = (end - start).normalize_or(self.direction);
            self.runners.running().iter().flat_map(move |runner| {
                let place = start + way * runner.distance(share);
                let shown = PieceSetting {
                    placement: self.placement_along(place, way, width),
                    growth: width / self.scale,
                    stretch: runner.size(),
                    opacity,
                    age: runner.age(share),
                    spun: runner.age(share),
                    reach: None,
                    seed: self.seed,
                    turn: Quat::IDENTITY,
                    moment: None,
                };
                shown.show(&definition.piece)
            })
        })
    }

    /// The axes of something as wide as it is at a place, which points along a way.
    fn placement_along(&self, place: Vec3, way: Vec3, width: f32) -> Affine3A {
        let way = way.normalize_or(self.direction);
        placement_at(place, way, &ProjectileLook::default(), width)
    }

    /// What is still seen of it once this tick is over: of all of it if it is gone, or of the last stretch of what links
    /// it to its unit if that is gone.
    pub(in crate::battle) fn afterglows(&self) -> Vec<Afterglow> {
        let left = |(piece, setting)| Afterglow::of(self, piece, setting);
        if self.is_gone() {
            let whole = self.own_settings(1.0).chain(self.end_settings(1.0));
            return whole.filter_map(left).collect();
        }
        let lost = self.previous_strand.bends.last();
        let lost = lost.filter(|_| self.previous_strand.bends.len() > self.strand.bends.len());
        let link = self.definition().and_then(|definition| definition.link.as_ref());
        let pieces = lost.zip(link).into_iter().flat_map(|(&place, link)| {
            let pieces = link.ends.values().filter(|piece| piece.is_at_tail);
            pieces.map(move |piece| (piece, self.end_setting(place, 1.0)))
        });
        pieces.filter_map(left).collect()
    }

    /// The flames of its jet and their transforms to the world, `share` of a tick after the previous one.
    pub fn flames(&self, share: f32) -> impl Iterator<Item = (&JetFlame, Affine3A)> {
        let place = self.placement_between(share);
        let jet = self.definition().and_then(|definition| definition.jet.as_ref());
        jet.into_iter().flat_map(move |jet| {
            let flames = jet.flames.iter().enumerate();
            flames.map(move |(index, flame)| {
                let size = Vec3::from(jet.flicker.size(self.ticks as usize, index)) * flame.size;
                (flame, place * flame_place(flame) * Affine3A::from_scale(size))
            })
        })
    }

    /// Its trails and their places in the world, `share` of a tick after the previous one.
    pub fn trails(&self, share: f32) -> impl Iterator<Item = (&TrailDefinition, Vec<[Vec3; 2]>)> {
        let definitions = self
            .definition()
            .into_iter()
            .flat_map(|definition| &definition.trails);
        let trails = definitions.zip(&self.trails);
        trails.map(move |(definition, trail)| (definition, trail.between(share)))
    }

    /// Makes its trails follow it, once it has moved.
    pub(in crate::battle) fn follow_trails(&mut self) {
        if self.trails.is_empty() {
            return;
        }
        let placement = self.placement();
        let carrier = TrailCarrier {
            placement,
            base: placement,
            movement: self.position - self.previous,
        };
        let profile = Arc::clone(&self.profile);
        let definition = profile.borg.projectiles.get(self.name.as_str());
        let definitions = definition.into_iter().flat_map(|definition| &definition.trails);
        for (definition, trail) in definitions.zip(&mut self.trails) {
            trail.advance(&definition.shape(), carrier);
        }
    }

    /// Moment of the colours of its first piece, which is the number of its team unless it has its own.
    pub(in crate::battle) fn colour_moment(&self) -> f32 {
        let mut pieces = self
            .definition()
            .into_iter()
            .flat_map(ProjectileDefinition::pieces);
        let piece = pieces.next();
        piece.map_or(self.team as f32, |piece| piece.moment(self.team))
    }

    /// Share of it that is seen, `share` of a tick after the previous one.
    #[must_use]
    pub fn opacity(&self, share: f32) -> f32 {
        self.previous_look.towards(&self.look, share).opacity
    }

    /// Colour added to its own, `share` of a tick after the previous one.
    #[must_use]
    pub fn glow(&self, share: f32) -> Vec3 {
        self.previous_look.towards(&self.look, share).glow
    }

    /// The piece that shows a beam and its transform to the world, `share` of a tick after the previous one.
    #[must_use]
    pub fn beam(&self, share: f32) -> Option<(&BeamDefinition, Affine3A)> {
        let beam = self.definition()?.beam.as_ref()?;
        let place = self.previous.lerp(self.position, share);
        if let Some(ray) = &self.ray {
            let way = ray.previous_tip.lerp(ray.tip, share) - place;
            let shape = BeamShape {
                length: way.length(),
                width: self.shape.width,
            };
            return Some((beam, shape.placement_from(beam.piece_length, way, place)));
        }
        let tip = place;
        let way = (tip - self.origin).try_normalize().unwrap_or(self.direction);
        let shape = self.previous_shape.towards(&self.shape, share);
        Some((beam, shape.placement(beam.piece_length, way, tip)))
    }

    /// What links it to its unit and the transform to the world of each of its straight stretches, `share` of a tick
    /// after the previous one.
    #[must_use]
    pub fn link(&self, share: f32) -> Option<(&LinkDefinition, Vec<Affine3A>)> {
        let definition = self.definition()?;
        let link = definition.link.as_ref()?;
        let places = self.link_places(link_start(definition, link), share);
        let stretches = places.windows(2).filter_map(|ends| {
            let way = ends[1] - ends[0];
            let shape = BeamShape {
                length: way.length(),
                width: self.scale,
            };
            Some(shape.placement_from(link.piece_length, way.try_normalize()?, ends[0]))
        });
        Some((link, stretches.collect()))
    }

    /// The places that what links it to its unit goes through from `start`, which is relative to the place it leaves
    /// from, `share` of a tick after the previous one.
    fn link_places(&self, start: Vec3, share: f32) -> Vec<Vec3> {
        let before = self
            .previous_strand
            .places(self.previous_home.transform_point3(start), self.previous);
        let mut places = self
            .strand
            .places(self.home.transform_point3(start), self.position);
        if before.len() == places.len() {
            for (place, before) in places.iter_mut().zip(before) {
                *place = before.lerp(*place, share);
            }
        }
        places
    }

    /// Both ends of the line it draws, or else of what links it to its unit, `share` of a tick after the previous one.
    pub(super) fn runner_line(&self, share: f32) -> Option<(Vec3, Vec3)> {
        if let Some(tail) = self.tail {
            let tail = self.previous_tail.unwrap_or(tail).lerp(tail, share);
            return Some((tail, self.previous.lerp(self.position, share)));
        }
        let definition = self.definition()?;
        let places = self.link_places(link_start(definition, definition.link.as_ref()?), share);
        places.first().copied().zip(places.last().copied())
    }

    /// The pieces at the ends of what links it to its unit, `share` of a tick after the previous one.
    pub fn link_ends(&self, share: f32) -> impl Iterator<Item = ShownPiece<'_>> {
        let ends = self.end_settings(share);
        ends.flat_map(|(piece, setting)| setting.show(piece))
    }

    /// The pieces at the ends of what links it to its unit and how they are, `share` of a tick after the previous one.
    fn end_settings(&self, share: f32) -> impl Iterator<Item = (&ProjectilePiece, PieceSetting)> {
        let definition = self.definition();
        let link = definition.and_then(|definition| Some((definition, definition.link.as_ref()?)));
        link.into_iter().flat_map(move |(definition, link)| {
            let places = self.link_places(link_start(definition, link), share);
            let is_seen = places.first() != places.last() || places.len() > SHORTEST_LINE;
            let stretches = places.len() - 1;
            let at = move |piece: &ProjectilePiece| {
                if piece.is_at_tail {
                    0..stretches
                } else {
                    stretches..stretches + 1
                }
            };
            let pieces = link.ends.values().filter(move |_| is_seen);
            pieces.flat_map(move |piece| {
                let places = places[at(piece)].to_vec();
                places
                    .into_iter()
                    .map(move |place| (piece, self.end_setting(place, share)))
            })
        })
    }

    /// How a piece at an end of what links it to its unit is, `share` of a tick after the previous one.
    fn end_setting(&self, place: Vec3, share: f32) -> PieceSetting {
        let age = self.ticks.saturating_sub(1) as f32 + share;
        PieceSetting {
            placement: self.placement_along(place, self.direction, self.scale),
            growth: 1.0,
            stretch: Vec3::ONE,
            opacity: 1.0,
            age,
            spun: age,
            reach: None,
            seed: self.seed,
            turn: Quat::IDENTITY,
            moment: None,
        }
    }

    /// Where what links it to its unit starts, or the place it leaves from when nothing does.
    pub(in crate::battle::projectile) fn link_place(&self) -> Vec3 {
        if let Some(start) = self.strand.start {
            return start;
        }
        let definition = self.definition();
        let start = definition.map_or(Vec3::ZERO, |definition| match &definition.link {
            Some(link) => link_start(definition, link),
            None => definition.offset.into(),
        });
        self.at_home(start)
    }
}

/// Where what links a projectile to its unit starts, relative to its joint.
fn link_start(definition: &ProjectileDefinition, link: &LinkDefinition) -> Vec3 {
    link.offset.unwrap_or(definition.offset).into()
}
