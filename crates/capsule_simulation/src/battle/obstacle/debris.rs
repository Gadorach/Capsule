use capsule_content::definition::obstacle::{DebrisPiece, DebrisRules};
use fastrand::Rng;
use glam::{Affine3A, EulerRot, Quat, Vec3};

use super::Obstacle;
use crate::arena::{Arena, Surface};
use crate::luck::Draw;

/// Distance from the middle of an obstacle under which one of its pieces goes straight up.
const LEAST_DISTANCE: f32 = 0.814;
/// The two ways a piece can turn, one after the other.
const WAYS: [f32; 2] = [-1.0, 1.0];

/// A piece of an obstacle that has broken, which flies away.
#[derive(Debug, Clone, PartialEq)]
pub struct Debris {
    /// Position of the obstacle among those of the battle.
    pub obstacle: usize,
    /// Piece of the scene of the obstacle that shows it.
    pub piece: usize,
    place: Place,
    previous: Place,
    /// Distance it goes in a tick.
    speed: Vec3,
    /// What its vertical speed gains in a tick.
    fall: f32,
    /// Angles it turns by in a tick, around each axis.
    spin: Vec3,
    /// Times it has met the floor.
    landings: u32,
    /// Ticks left before it disappears.
    ticks_left: u32,
    /// Ticks left before it disappears once it lies still.
    rest_left: Option<u32>,
}

/// Where a piece is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    position: Vec3,
    /// Angles around each axis, in radians.
    angles: Vec3,
}

impl Debris {
    /// The pieces an obstacle breaks into, `index` being its position among those of the battle.
    pub(super) fn of<'a>(
        (index, obstacle): (usize, &'a Obstacle),
        rules: &'a DebrisRules,
        chance: &'a mut Rng,
    ) -> impl Iterator<Item = Self> + 'a {
        let pieces = obstacle.definition().debris.iter().zip(WAYS.iter().cycle());
        pieces.map(move |(piece, &way)| {
            let speed = chance.pick(&rules.speeds).copied().unwrap_or_default();
            Self::new((index, obstacle), piece, (rules, way, speed))
        })
    }

    fn new(
        (index, obstacle): (usize, &Obstacle),
        piece: &DebrisPiece,
        (rules, way, speed): (&DebrisRules, f32, f32),
    ) -> Self {
        let placement = obstacle.placement(1.0);
        let position = placement.transform_point3(piece.offset.into());
        let away = position - Vec3::from(placement.translation);
        let direction = if away.length() < LEAST_DISTANCE {
            Vec3::Y
        } else {
            away.normalize_or(Vec3::Y)
        };
        let (z, y, x) = Quat::from_mat3a(&placement.matrix3).to_euler(EulerRot::ZYX);
        let place = Place {
            position,
            angles: Vec3::new(x, y, z),
        };
        let speed = direction * speed;
        Self {
            obstacle: index,
            piece: piece.piece,
            place,
            previous: place,
            speed,
            fall: -speed.y / rules.rise_ticks,
            spin: Vec3::new(rules.tilt, rules.turn * way, rules.tilt).map(f32::to_radians),
            landings: 0,
            ticks_left: rules.ticks,
            rest_left: None,
        }
    }

    /// Its transform to the world, `share` of the last tick having passed.
    #[must_use]
    pub fn placement(&self, share: f32) -> Affine3A {
        let position = self.previous.position.lerp(self.place.position, share);
        let Vec3 { x, y, z } = self.previous.angles.lerp(self.place.angles, share);
        Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::ZYX, z, y, x), position)
    }

    /// Whether it lies still and is about to disappear, which makes it blink every other tick.
    #[must_use]
    pub const fn is_blinking(&self) -> bool {
        self.rest_left.is_some() && self.ticks_left.is_multiple_of(2)
    }

    /// Lets a tick pass, and tells whether the piece is still there.
    pub(super) fn advance(&mut self, rules: &DebrisRules, arena: &Arena) -> bool {
        self.previous = self.place;
        self.ticks_left = self.ticks_left.saturating_sub(1);
        if let Some(left) = &mut self.rest_left {
            *left = left.saturating_sub(1);
            return *left > 0 && self.ticks_left > 0;
        }
        self.place.position += self.speed;
        self.speed.y += self.fall;
        self.place.angles += self.spin;
        self.bounce(rules, arena);
        self.ticks_left > 0
    }

    fn bounce(&mut self, rules: &DebrisRules, arena: &Arena) {
        let Some(crossing) = arena.crossing(self.previous.position, self.place.position) else {
            return;
        };
        self.place.position = crossing.place;
        self.speed = self.speed.reflect(crossing.normal) * rules.bounce;
        if crossing.surface == Surface::Floor {
            self.landings += 1;
            if self.landings >= rules.landings {
                self.rest_left = Some(rules.rest_ticks);
            }
        }
    }
}
