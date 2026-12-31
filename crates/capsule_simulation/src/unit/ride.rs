use glam::Vec3;

use super::CarrierId;
use crate::arena::StandingPlatform;

/// What a unit or a shot stands on, when it is not the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ride {
    pub(crate) carrier: CarrierId,
    /// Number of the part of it that carries.
    pub(crate) platform: usize,
}

impl Ride {
    /// The platforms of a carrier, each one with the way to name it.
    pub(crate) fn over(
        carrier: CarrierId,
        platforms: &[StandingPlatform],
    ) -> impl Iterator<Item = (Self, &StandingPlatform)> {
        let platforms = platforms.iter().enumerate();
        platforms.map(move |(platform, top)| (Self { carrier, platform }, top))
    }

    /// The highest of the platforms of a carrier that holds a unit at a place, and its height.
    ///
    /// The feet of the unit were at the height `feet` a tick ago, and what it stood on then, `last`, still holds it.
    pub(crate) fn on(
        (carrier, platforms): (CarrierId, &[StandingPlatform]),
        last: Option<Self>,
        place: Vec3,
        feet: f32,
    ) -> Option<(f32, Self)> {
        let heights = Self::over(carrier, platforms).filter_map(|(here, top)| {
            let height = if last == Some(here) {
                top.height_at(place.x, place.z)
            } else {
                top.height_under(place.x, place.z, feet)
            };
            Some((height?, here))
        });
        heights.max_by(|(first, _), (second, _)| first.total_cmp(second))
    }
}
