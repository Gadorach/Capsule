//! A single viewport, using the actual vertical lens and view direction.
use super::SoundPlace;
use capsule_content::definition::audio::SoundPlacement;
use capsule_simulation::unit::UnitId;
use glam::Vec3;

pub(super) struct Listener {
    eye: Vec3,
    forward: Vec3,
    horizontal: Vec3,
    placement: SoundPlacement,
    player: Option<UnitId>,
}
impl Listener {
    pub(super) fn new(scene: &crate::game::Match) -> Self {
        let eye = scene.camera.eye;
        let forward = (scene.camera.focus - eye).normalize_or_zero();
        let player = scene.player();
        let fov = if player.is_some() { 49f32 } else { 41f32 };
        let half_width = (fov.to_radians() / 2.).tan() * (960. / 544.);
        Self {
            eye,
            forward,
            horizontal: forward.cross(Vec3::Y).normalize_or_zero() / half_width,
            placement: scene.battle.rules().definition().sounds.placement,
            player,
        }
    }
    pub(super) fn place(&self, position: Vec3, unit: Option<UnitId>, near: bool) -> SoundPlace {
        let offset = position - self.eye;
        // A sound behind the camera stays on the same side as a sound
        // reflected into the picture in front of it.
        let x = offset.dot(self.horizontal) / offset.dot(self.forward).abs();
        let pan = if x.is_finite() { x.clamp(-1., 1.) } else { 0. };
        let mut distance = offset.length();
        if near && unit.is_some() && unit == self.player {
            distance *= self.placement.near_share;
        }
        SoundPlace::at(self.placement, Some(distance), pan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_follows_the_camera_and_near_gain_only_follows_the_player() {
        let player = UnitId::new(2);
        let listener = Listener {
            eye: Vec3::ZERO,
            forward: -Vec3::Z,
            horizontal: Vec3::X,
            placement: SoundPlacement {
                steps: 127.,
                step_distance: 40.,
                most_lost_steps: 95.,
                near_share: 0.2,
            },
            player: Some(player),
        };
        let left = Vec3::new(-200., 0., -400.);
        assert_eq!(listener.place(left, None, false).pan, -0.5);
        assert_eq!(listener.place(-left, None, false).pan, 0.5);
        assert_eq!(listener.place(Vec3::ZERO, None, false), SoundPlace::everywhere());
        let point = -Vec3::Z * 1000.;
        let volume = |unit, near| listener.place(point, Some(unit), near).volume;
        assert_eq!(volume(player, true), 122. / 127.);
        assert_eq!(volume(player, false), 102. / 127.);
        assert_eq!(volume(UnitId::new(1), true), volume(player, false));
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn jet_release_stops_only_its_owner_and_pause_silences_the_rest() -> anyhow::Result<()> {
        use crate::audio::{Audio, SoundName};
        use anyhow::Context;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, _) = crate::cache::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut audio = Audio::new(&lib, None);
        let mut samples = vec![[0.; 2]; 48000];
        let mut audible = |audio: &mut Audio<'_>| {
            audio.mixer.render(&mut samples);
            samples[36000..].iter().flatten().any(|v| v.abs() > 0.00001)
        };
        let place = SoundPlace::everywhere();
        assert!(audio.effect(&SoundName::Number(40), 1, place));
        assert!(audible(&mut audio));
        assert!(audio.effect(&SoundName::Number(41), 2, place));
        assert!(audible(&mut audio));
        assert!(audio.effect(&SoundName::Number(41), 1, place));
        assert!(!audible(&mut audio));
        assert!(audio.effect(&SoundName::Number(40), 2, place));
        assert!(audible(&mut audio));
        audio.hush(true);
        assert!(!audible(&mut audio));
        audio.hush(false);
        assert!(!audible(&mut audio));
        Ok(())
    }
}
