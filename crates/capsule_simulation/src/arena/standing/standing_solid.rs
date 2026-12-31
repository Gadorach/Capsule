use super::StandingPlatform;
use crate::contact::ConvexVolume;

/// Something that stands on the stage: it keeps the units out, and carries them.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct StandingSolid {
    /// Its number among everything that can stand there.
    pub(crate) number: usize,
    /// What keeps the units out.
    pub(crate) volumes: Vec<ConvexVolume>,
    /// What the units stand on.
    pub(crate) platforms: Vec<StandingPlatform>,
    /// For each platform, the number of the volume whose top it is, if it is one.
    pub(crate) bases: Vec<Option<usize>>,
}

impl StandingSolid {
    /// What keeps a unit out, except the volume that carries it when it stands on a platform.
    pub(crate) fn volumes_around(&self, platform: Option<usize>) -> impl Iterator<Item = &ConvexVolume> {
        let base = platform.and_then(|platform| *self.bases.get(platform)?);
        let volumes = self.volumes.iter().enumerate();
        volumes
            .filter(move |&(number, _)| Some(number) != base)
            .map(|(_, volume)| volume)
    }

    /// The highest of its platforms at a place, if any is there.
    pub(crate) fn top_at(&self, x: f32, z: f32) -> Option<f32> {
        let tops = self.platforms.iter();
        tops.filter_map(|platform| platform.height_at(x, z))
            .max_by(f32::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use glam::Affine3A;

    use super::*;

    #[test]
    fn the_volume_a_unit_stands_on_does_not_keep_it_out() {
        let volume = |x: f32| {
            let volume = Volume {
                joint: None,
                centre: [x, 0.0, 0.0],
                shape: Shape::Sphere { radius: 10.0 },
            };
            ConvexVolume::new(&volume, &Affine3A::IDENTITY, 1.0)
        };
        let solid = StandingSolid {
            volumes: vec![volume(0.0), volume(50.0)],
            bases: vec![None, Some(0)],
            ..StandingSolid::default()
        };
        let around = |platform| solid.volumes_around(platform).cloned().collect::<Vec<_>>();
        assert_eq!(around(None), solid.volumes);
        assert_eq!(around(Some(0)), solid.volumes);
        assert_eq!(around(Some(1)), [volume(50.0)]);
    }
}
