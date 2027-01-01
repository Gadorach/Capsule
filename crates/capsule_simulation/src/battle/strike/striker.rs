use capsule_content::definition::borg::combat::{PushOrigin, Shape, StrikeDefinition, SwingHit, Volume};
use glam::{Affine3A, Vec3, Vec3Swizzles};

use super::{Approach, StrikerVolume};
use crate::angle::Heading;
use crate::battle::{BattleUnit, Projectile};
use crate::contact::ConvexVolume;
use crate::unit::{ActiveSwing, UnitId, UnitPose, UnitProfile};

/// Movement under which a direction means nothing.
const SMALLEST_MOVEMENT: f32 = 0.001;
/// Movement in a tick under which a sphere stands still.
const SMALLEST_SWEEP: f32 = 0.5;
/// Slot of the joint that holds the body of a unit.
const BODY: usize = 0;

/// Something that can hit the units: the swing of a unit, or a projectile.
pub(super) struct Striker<'a> {
    pub(super) attacker: UnitId,
    pub(super) team: usize,
    pub(super) profile: &'a UnitProfile,
    pub(super) swing: &'a ActiveSwing,
    /// Size that decides how strong it is.
    pub(super) strength: f32,
    /// Whether it never hits its unit, nor what this unit has shot.
    pub(super) spares_owner: bool,
    /// Where the attacker is, or where the projectile was.
    origin: Vec3,
    /// Where it is.
    position: Vec3,
    /// Direction the body of the unit looks in, tilted with it.
    front: Vec3,
    /// How far it has gone in this tick, or in the last one it was free to move in.
    movement: Vec3,
    /// Size of its unit.
    pub(super) size: f32,
    place: StrikerPlace<'a>,
}

/// Where the volumes of a striker are, a tick ago and now.
enum StrikerPlace<'a> {
    /// On the joints of a unit.
    Unit(&'a UnitPose, &'a UnitPose),
    /// Around a projectile.
    Projectile {
        /// Its transforms.
        places: (Affine3A, Affine3A),
        /// What the radius of its hits is multiplied by.
        scales: (f32, f32),
        /// Whether it is the line between them.
        is_line: bool,
    },
}

impl<'a> Striker<'a> {
    /// The swings of a unit.
    pub(super) fn of_unit(id: UnitId, unit: &'a BattleUnit) -> impl Iterator<Item = Self> {
        let state = unit.state();
        let swings = state.layers().filter_map(|layer| layer.swing.as_ref());
        swings.map(move |swing| Self {
            attacker: id,
            team: state.team,
            profile: unit.profile(),
            swing,
            strength: state.size,
            spares_owner: false,
            origin: state.position,
            position: state.position,
            front: front(unit),
            movement: meaning(unit.movement()).unwrap_or(state.last_movement),
            size: state.size,
            place: StrikerPlace::Unit(unit.previous_pose(), unit.pose()),
        })
    }

    /// A projectile and the unit it comes from.
    pub(super) fn of_projectile(projectile: &'a Projectile, owner: &BattleUnit) -> Self {
        Self {
            attacker: projectile.owner,
            team: projectile.team,
            profile: &projectile.profile,
            swing: &projectile.swing,
            strength: projectile.strength(),
            spares_owner: projectile.spares_owner,
            origin: projectile.previous,
            position: projectile.position,
            front: front(owner),
            movement: meaning(projectile.position - projectile.previous).unwrap_or(projectile.direction),
            size: projectile.scale(),
            place: StrikerPlace::Projectile {
                places: projectile.passage(),
                scales: projectile.hit_scales(),
                is_line: projectile.is_line(),
            },
        }
    }

    /// The hits that strike in this tick, with what they do and where they are, the last ones of the swing first.
    pub(super) fn hits(&self) -> Vec<(&'a StrikeDefinition, StrikerVolume)> {
        let strikes = &self.profile.borg.strikes;
        let hits = self.swing.striking(self.profile.swing(&self.swing.name));
        let hits = hits.filter_map(|(hit, has_started)| {
            let strike = strikes.get(&hit.strike)?;
            let mut volume = self.volume(hit, has_started);
            volume.nearest_to = volume.nearest_to.filter(|_| !strike.pierces);
            Some((strike, volume))
        });
        let mut hits = hits.collect::<Vec<_>>();
        hits.reverse();
        hits
    }

    fn volume(&self, hit: &SwingHit, has_started: bool) -> StrikerVolume {
        let (previous, current) = self.volumes(&hit.volume);
        let centre = current.centre();
        let is_line = matches!(self.place, StrikerPlace::Projectile { is_line: true, .. });
        // A hit that starts now was nowhere a tick ago.
        let is_new = has_started && !is_line;
        let approach = self.approach(
            &hit.volume.shape,
            if is_new { &current } else { &previous },
            &current,
        );
        StrikerVolume {
            movement: if has_started {
                Vec3::ZERO
            } else {
                centre - previous.centre()
            },
            volume: match (hit.volume.shape, approach) {
                (Shape::Sphere { .. }, Some(Approach::Going { .. }))
                | (Shape::Capsule { .. }, Some(Approach::Sweeping(_))) => current.swept(&previous),
                _ => current,
            },
            centre,
            approach,
            nearest_to: match approach {
                Some(Approach::Going { start, .. }) => Some(start),
                Some(Approach::Standing { .. } | Approach::Sweeping(_)) | None => None,
            },
            strikes_only_units: hit.strikes_only_units,
        }
    }

    /// How a hit of some shape comes, unless it goes at everything the same way.
    fn approach(&self, shape: &Shape, previous: &ConvexVolume, current: &ConvexVolume) -> Option<Approach> {
        let radius = current.radius();
        let movement = current.centre() - previous.centre();
        match shape {
            Shape::Sphere { .. } if movement.length() > SMALLEST_SWEEP => Some(Approach::Going {
                start: previous.start(),
                radius,
            }),
            Shape::Sphere { .. } => Some(Approach::Standing {
                place: current.centre(),
                holder: match self.place {
                    StrikerPlace::Unit(..) => self.position,
                    StrikerPlace::Projectile { .. } => current.centre(),
                },
            }),
            // One that is slower than it is wide only counts by its first end.
            Shape::Capsule { .. } if movement.length() < radius => Some(Approach::Going {
                start: current.start(),
                radius,
            }),
            Shape::Capsule { .. } | Shape::Quad { .. } => {
                Some(Approach::Sweeping(meaning(movement).unwrap_or(self.movement)))
            }
            Shape::Box { .. } | Shape::Cylinder { .. } => None,
        }
    }

    fn volumes(&self, volume: &Volume) -> (ConvexVolume, ConvexVolume) {
        let (places, scales) = match &self.place {
            StrikerPlace::Unit(previous, current) => {
                let places = [previous, current].map(|pose| pose.volume_axes(volume.joint));
                (places.into(), (self.size, self.size))
            }
            StrikerPlace::Projectile { places, scales, .. } => (*places, *scales),
        };
        (
            ConvexVolume::new(volume, &places.0, scales.0),
            ConvexVolume::new(volume, &places.1, scales.1),
        )
    }

    /// Direction a hit pushes what it strikes in, and how far up, in degrees.
    ///
    /// `struck` is where that is, and `centre` the centre of its part that is hit.
    pub(super) fn push(
        &self,
        strike: &StrikeDefinition,
        volume: &StrikerVolume,
        (struck, centre): (Vec3, Vec3),
    ) -> (Heading, f32) {
        let way = match strike.push_origin {
            PushOrigin::Movement => self.movement,
            PushOrigin::Attacker => struck - self.position,
            PushOrigin::Volume => meaning(volume.movement).unwrap_or(self.movement),
            PushOrigin::Centres => centre - volume.centre,
            PushOrigin::Facing => self.front,
        };
        // What goes nowhere pushes along the stage.
        let way = meaning(way).unwrap_or(Vec3::Z);
        // The original takes the square of the distance along the ground, which flattens what is far.
        let rise = libm::atan2f(way.y, way.xz().length_squared()).to_degrees();
        let heading = Heading::of(way.xz()).turned(strike.push_turn);
        (heading, rise + strike.push_rise)
    }

    /// Distance from the attacker, or from where the projectile was, to a place.
    pub(super) fn distance(&self, place: Vec3) -> f32 {
        self.origin.distance(place)
    }
}

/// A movement, unless it is too short to have a direction.
fn meaning(movement: Vec3) -> Option<Vec3> {
    Some(movement).filter(|movement| movement.length() > SMALLEST_MOVEMENT)
}

/// Direction the body of a unit looks in.
fn front(unit: &BattleUnit) -> Vec3 {
    unit.pose().joint(Some(BODY)).z_axis.into()
}
