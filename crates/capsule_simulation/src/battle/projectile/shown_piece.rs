use std::f32::consts::TAU;

use capsule_content::definition::borg::combat::{PiecePulse, ProjectilePiece};
use capsule_content::definition::common::numbers_at;
use glam::{Affine3A, EulerRot, Mat3, Quat, Vec3};

use super::piece_state::PieceState;
use crate::battle::orientation::pointing_along;
use crate::luck::Draw;

/// A piece of a projectile as it is seen at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownPiece<'a> {
    /// The piece.
    pub piece: &'a ProjectilePiece,
    /// Its position in its scene.
    pub index: usize,
    /// Moments of its colours it has gone through since the projectile appeared.
    pub played: f32,
    /// Transform from the piece to the world.
    pub placement: Affine3A,
    /// Its own turn and size, whatever the projectile points to.
    pub shape: Mat3,
    /// Share of it that is seen, from 0 to 1.
    pub opacity: f32,
    /// Moment of its colours, or nothing for the one of its definition.
    pub moment: Option<f32>,
}

impl ShownPiece<'_> {
    /// Its transform to the world for who watches it from a place.
    #[must_use]
    pub fn seen_from(&self, eye: Vec3) -> Affine3A {
        if !self.piece.faces_camera {
            return self.placement;
        }
        let centre = Vec3::from(self.placement.translation);
        let axes = pointing_along((eye - centre).normalize_or(Vec3::Z));
        Affine3A::from_mat3_translation(axes * self.shape, centre)
    }
}

/// What a projectile gives to all its pieces at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PieceSetting {
    /// Transform from the projectile to the world.
    pub(super) placement: Affine3A,
    /// What the size of the projectile has been multiplied by since it left.
    pub(super) growth: f32,
    /// What the size of the pieces is multiplied by along their axes.
    pub(super) stretch: Vec3,
    /// Share of them that is seen.
    pub(super) opacity: f32,
    /// Ticks since the projectile appeared.
    pub(super) age: f32,
    /// Ticks its pieces have spun for.
    pub(super) spun: f32,
    /// Distance from the start of a ray to its end, for a projectile of the usual width.
    pub(super) reach: Option<f32>,
    /// What chance starts from.
    pub(super) seed: u64,
    /// How they are turned besides their definitions.
    pub(super) turn: Quat,
    /// Moment of their colours, or nothing for the one of their definitions.
    pub(super) moment: Option<f32>,
}

impl PieceSetting {
    /// The same for a piece that has a state of its own, on a projectile of a width.
    pub(super) fn changed_by(self, state: &PieceState, width: f32) -> Self {
        let place = |place| Affine3A::from_mat3_translation(Mat3::from_diagonal(Vec3::splat(width)), place);
        Self {
            placement: state.place.map_or(self.placement, place),
            stretch: self.stretch * state.stretch,
            turn: state.rotation(),
            moment: state.moment,
            ..self
        }
    }

    /// Everything that is seen of a piece at that moment.
    pub(super) fn show<'a>(self, piece: &'a ProjectilePiece) -> impl Iterator<Item = ShownPiece<'a>> {
        let moments = match &piece.pulse {
            Some(pulse) => moments(pulse, self.age),
            None => vec![self.age],
        };
        moments.into_iter().map(move |moment| self.show_at(piece, moment))
    }

    /// A piece some ticks after its changes have started.
    fn show_at<'a>(&self, piece: &'a ProjectilePiece, moment: f32) -> ShownPiece<'a> {
        let [x, y, z] = piece.turn.map(f32::to_radians);
        let own = Quat::from_euler(EulerRot::YXZ, y, x, z);
        let start = Quat::from_rotation_z(self.start_of(piece, moment));
        let turned = self.turn * self.scatter(piece) * self.turn_of(piece) * own * start;
        let mut size = self.stretch * Vec3::from(piece.stretch);
        let beat = piece.pulse.as_ref().map(|pulse| PulseBeat::of(pulse, moment));
        let beat = beat.unwrap_or(PulseBeat::REST);
        size *= beat.size;
        if piece.keeps_size {
            size *= if self.growth > 0.0 {
                self.growth.recip()
            } else {
                0.0
            };
        }
        if let Some((length, reach)) = piece.reaches.zip(self.reach) {
            size.z = self.stretch.z * reach / length;
        }
        let shape = Mat3::from_diagonal(size) * Mat3::from_quat(turned);
        let way = if piece.pulse.as_ref().is_some_and(|pulse| pulse.keeps_places) {
            self.unscaled(beat.place)
        } else {
            self.stretch * beat.place
        };
        let place = self.stretch * Vec3::from(piece.offset) + way;
        ShownPiece {
            piece,
            index: self.choose(piece),
            played: piece.frame_rate * self.age,
            placement: self.placement * Affine3A::from_mat3_translation(shape, place),
            opacity: self.opacity * beat.opacity,
            shape: shape * self.placement.matrix3.x_axis.length(),
            moment: self.moment,
        }
    }

    /// A way along the axes of the projectile that is as long whatever its size.
    fn unscaled(&self, way: Vec3) -> Vec3 {
        let axes = self.placement.matrix3;
        let sizes = Vec3::new(axes.x_axis.length(), axes.y_axis.length(), axes.z_axis.length());
        // What has no size is not seen, wherever it is.
        Vec3::select(sizes.cmpgt(Vec3::ZERO), way / sizes, Vec3::ZERO)
    }

    /// Angle that chance chooses for a piece whose changes started some ticks before, the same one until the next ones.
    fn start_of(&self, piece: &ProjectilePiece, moment: f32) -> f32 {
        if !piece.any_turn {
            return 0.0;
        }
        let (delay, pulses) = piece.pulse.as_ref().map_or((0, 0.0), |pulse| {
            let start = self.age - pulse.delay as f32 - moment;
            let period = pulse.every.unwrap_or(pulse.period).max(1);
            (pulse.delay, (start / period as f32).round())
        });
        let own = [piece.piece as u64, delay.into(), pulses as u64];
        let seed = own.into_iter().fold(self.seed, |seed, number| {
            fastrand::Rng::with_seed(seed.wrapping_add(number)).u64(..)
        });
        fastrand::Rng::with_seed(seed).f32() * TAU
    }

    /// Position of a piece in its scene, which stays the same from a moment to the next one.
    fn choose(&self, piece: &ProjectilePiece) -> usize {
        let mut chance = fastrand::Rng::with_seed(self.seed);
        piece.piece + chance.index(piece.choices.max(1))
    }

    /// How chance turns a piece for its current pulse.
    fn scatter(&self, piece: &ProjectilePiece) -> Quat {
        let pulse = piece.pulse.as_ref();
        let Some((pulse, step)) = pulse.and_then(|pulse| Some((pulse, pulse.turn_step?))) else {
            return Quat::IDENTITY;
        };
        let started = (self.age - pulse.delay as f32).max(0.0) as u32 / pulse.period.max(1);
        let start = pulse.delay + started * pulse.period;
        let mut chance = fastrand::Rng::with_seed(self.seed.wrapping_add(start.into()));
        let steps = (TAU / step.to_radians()).round() as u32;
        Quat::from_rotation_z(chance.u32(0..steps.max(1)) as f32 * step.to_radians())
    }

    /// How a piece is turned at that moment.
    fn turn_of(&self, piece: &ProjectilePiece) -> Quat {
        let mut own_chance = fastrand::Rng::with_seed(self.seed.wrapping_add(piece.piece as u64));
        if piece.spins_freely {
            let spin = Vec3::from(piece.spin.map(f32::to_radians));
            let first = spin.normalize_or_zero() * own_chance.f32() * TAU;
            let turned = spin * self.age;
            return Quat::from_scaled_axis(first + if own_chance.bool() { turned } else { -turned });
        }
        let Some(whirl) = piece.whirl else {
            let is_reversed = piece.spins_either_way && fastrand::Rng::with_seed(self.seed).bool();
            let spin = Vec3::from(piece.spin.map(f32::to_radians)) * self.spun;
            return Quat::from_scaled_axis(if is_reversed { -spin } else { spin });
        };
        let mut chance = own_chance;
        let share = chance.f32();
        let mut angle = |turn: f32| {
            let turned = turn.to_radians() * self.spun;
            chance.f32() * TAU + if chance.bool() { turned } else { -turned }
        };
        let around_x = angle(whirl * share);
        let around_y = angle(whirl * (1.0 - share));
        Quat::from_rotation_y(around_y) * Quat::from_rotation_x(around_x)
    }
}

/// What a pulse changes in a piece at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PulseBeat {
    /// What its size is multiplied by along its axes.
    size: Vec3,
    /// What is added to its place.
    place: Vec3,
    /// What its opacity is multiplied by.
    opacity: f32,
}

impl PulseBeat {
    /// Without any pulse.
    const REST: Self = Self {
        size: Vec3::ONE,
        place: Vec3::ZERO,
        opacity: 1.0,
    };

    /// Some ticks after the changes started.
    fn of(pulse: &PiecePulse, moment: f32) -> Self {
        let in_sizes = pulse
            .sizes_period
            .map_or(moment, |period| moment % period.max(1) as f32);
        let along = |moments, moment| numbers_at(moments, moment).map(|[_, x, y, z]| Vec3::new(x, y, z));
        let opacity = numbers_at(&pulse.opacities, moment);
        Self {
            size: along(&pulse.sizes, in_sizes).unwrap_or(Vec3::ONE),
            place: along(&pulse.places, moment).unwrap_or(Vec3::ZERO),
            opacity: opacity.map_or(1.0, |[_, opacity]| opacity),
        }
    }
}

/// How long each of the pieces that follow a pulse has changed, a number of ticks after the projectile appeared.
fn moments(pulse: &PiecePulse, age: f32) -> Vec<f32> {
    let age = age - pulse.delay as f32;
    let period = pulse.period.max(1) as f32;
    if age < 0.0 {
        return Vec::new();
    }
    let Some(every) = pulse.every else {
        return vec![age % period];
    };
    let every = every.max(1) as f32;
    let moments = std::iter::successors(Some(age % every), |moment| Some(moment + every));
    moments
        .take_while(|&moment| moment <= age && moment < period)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use glam::Vec3A;

    use super::*;

    fn setting(age: f32) -> PieceSetting {
        PieceSetting {
            placement: Affine3A::IDENTITY,
            growth: 1.0,
            stretch: Vec3::ONE,
            opacity: 1.0,
            age,
            spun: age,
            reach: Some(300.0),
            seed: 0,
            turn: Quat::IDENTITY,
            moment: None,
        }
    }

    fn pulsing() -> ProjectilePiece {
        ProjectilePiece {
            frame_rate: 0.5,
            reaches: Some(10.0),
            pulse: Some(PiecePulse {
                period: 10,
                delay: 5,
                every: None,
                turn_step: None,
                sizes: vec![[0.0, 1.0, 1.0, 1.0], [10.0, 3.0, 5.0, 1.0]],
                sizes_period: None,
                places: Vec::new(),
                keeps_places: false,
                opacities: vec![[0.0, 1.0], [5.0, 1.0], [10.0, 0.0]],
            }),
            ..ProjectilePiece::still(None, 0)
        }
    }

    #[test]
    fn a_piece_reaches_the_end_of_a_ray_whatever_its_pulse() {
        let piece = pulsing();
        let shown = setting(10.0).show(&piece).next().expect("a piece");
        let end = shown.placement.transform_point3(Vec3::new(1.0, 1.0, 10.0));
        assert!(end.abs_diff_eq(Vec3::new(2.0, 3.0, 300.0), 0.001), "{end}");
        assert_eq!(shown.opacity, 1.0);
    }

    #[test]
    fn the_colours_of_a_piece_go_on_with_its_age() {
        let piece = pulsing();
        let played = |age| setting(age).show_at(&piece, age).played;
        assert_eq!([0.0, 3.0].map(played), [0.0, 1.5]);
    }

    #[test]
    fn a_piece_with_a_state_of_its_own_can_leave_the_projectile() {
        let state = PieceState {
            place: Some(Vec3::X * 40.0),
            turn: Vec3::Y * 90.0,
            stretch: Vec3::splat(3.0),
            moment: Some(2.0),
            ..PieceState::default()
        };
        let piece = ProjectilePiece::still(None, 0);
        let shown = setting(1.0)
            .changed_by(&state, 2.0)
            .show(&piece)
            .next()
            .expect("a piece");
        let end = shown.placement.transform_point3(Vec3::Z);
        assert!(end.abs_diff_eq(Vec3::X * 46.0, 0.001), "{end}");
        assert_eq!(shown.moment, Some(2.0));
    }

    #[test]
    fn a_pulse_starts_again_and_again_after_its_delay() {
        let piece = pulsing();
        let opacity = |age| setting(age).show(&piece).next().map(|shown| shown.opacity);
        assert_eq!(
            [4.0, 5.0, 12.5, 15.0, 22.5].map(opacity),
            [None, Some(1.0), Some(0.5), Some(1.0), Some(0.5)]
        );
    }

    #[test]
    fn chance_turns_a_piece_again_at_each_pulse_only() {
        let mut piece = pulsing();
        piece.pulse.as_mut().unwrap().turn_step = Some(90.0);
        let angle = |age| {
            let turned = setting(age).scatter(&piece) * Vec3::X;
            libm::atan2f(turned.y, turned.x).to_degrees().round()
        };
        assert_eq!(angle(5.0), angle(14.0));
        let angles: Vec<_> = (0..20).map(|pulse| angle(5.0 + 10.0 * pulse as f32)).collect();
        assert!(angles.iter().all(|angle| angle % 90.0 == 0.0), "{angles:?}");
        assert!(angles.iter().any(|angle| *angle != angles[0]), "{angles:?}");
    }

    #[test]
    fn a_piece_can_start_again_before_it_is_over() {
        let mut piece = pulsing();
        piece.reaches = None;
        piece.pulse = Some(PiecePulse {
            period: 10,
            delay: 0,
            every: Some(4),
            turn_step: None,
            sizes: vec![[0.0, 1.0, 1.0, 1.0], [2.0, 3.0, 3.0, 1.0]],
            sizes_period: Some(2),
            places: vec![[0.0, 0.0, 0.0, 5.0], [10.0, 0.0, 0.0, 25.0]],
            keeps_places: true,
            opacities: Vec::new(),
        });
        let shown = |age| -> Vec<(f32, f32)> {
            let setting = PieceSetting {
                placement: Affine3A::from_scale(Vec3::splat(2.0)),
                ..setting(age)
            };
            let shown = setting.show(&piece);
            shown
                .map(|shown| (shown.placement.translation.z, shown.placement.x_axis.x))
                .collect()
        };
        assert_eq!(shown(1.0), [(7.0, 4.0)]);
        assert_eq!(shown(9.0), [(7.0, 4.0), (15.0, 4.0), (23.0, 4.0)]);
        assert_eq!(shown(12.0), [(5.0, 2.0), (13.0, 2.0), (21.0, 2.0)]);
    }

    #[test]
    fn chance_only_chooses_the_way_of_a_spin() {
        let piece = ProjectilePiece {
            spin: [0.0, 30.0, 0.0],
            spins_either_way: true,
            pulse: None,
            ..pulsing()
        };
        let angle = |seed| {
            let setting = PieceSetting { seed, ..setting(1.0) };
            setting.turn_of(&piece).to_scaled_axis().y.to_degrees().round()
        };
        let angles: Vec<_> = (0..20).map(angle).collect();
        assert!(angles.contains(&30.0) && angles.contains(&-30.0), "{angles:?}");
        assert!(angles.iter().all(|angle| angle.abs() == 30.0), "{angles:?}");
    }

    #[test]
    fn two_free_pieces_start_and_turn_each_on_its_own() {
        let piece = |piece| ProjectilePiece {
            piece,
            spin: [0.0, 30.0, 0.0],
            spins_freely: true,
            ..pulsing()
        };
        let turns = |index, seed| {
            let turn = |age| PieceSetting { seed, ..setting(age) }.turn_of(&piece(index));
            let way = (turn(0.0).inverse() * turn(1.0)).to_scaled_axis().y.to_degrees();
            (turn(0.0).to_scaled_axis().y, way.round())
        };
        let both: Vec<_> = (0..20).map(|seed| (turns(1, seed), turns(2, seed))).collect();
        assert!(both.iter().all(|(first, second)| first.0 != second.0), "{both:?}");
        assert!(both.iter().any(|(first, second)| first.1 != second.1), "{both:?}");
        assert!(both.iter().all(|(first, _)| first.1.abs() == 30.0), "{both:?}");
    }

    #[test]
    fn chance_turns_a_piece_at_each_of_its_pulses() {
        let piece = ProjectilePiece {
            any_turn: true,
            ..pulsing()
        };
        let start = |age, moment| setting(age).start_of(&piece, moment);
        assert_eq!(start(6.0, 1.0), start(14.0, 9.0));
        assert_ne!(start(14.0, 9.0), start(15.0, 0.0));
        assert_eq!(setting(6.0).start_of(&pulsing(), 1.0), 0.0);
    }

    #[test]
    fn a_piece_keeps_its_own_turn() {
        let piece = ProjectilePiece {
            turn: [0.0, -90.0, 0.0],
            ..ProjectilePiece::still(None, 0)
        };
        let shown = setting(3.0).show_at(&piece, 3.0);
        let ahead = shown.placement.transform_vector3(Vec3::Z);
        assert!(ahead.normalize().abs_diff_eq(Vec3::NEG_X, 0.001), "{ahead}");
    }

    #[test]
    fn a_piece_away_from_the_centre_follows_the_projectile() {
        let piece = ProjectilePiece {
            offset: [0.0, 0.0, -50.0],
            reaches: None,
            pulse: None,
            ..pulsing()
        };
        let placement = Affine3A::from_rotation_y(FRAC_PI_2);
        let shown = PieceSetting {
            placement,
            ..setting(3.0)
        };
        let shown = shown.show_at(&piece, 3.0);
        let place = shown.placement.transform_point3(Vec3::ZERO);
        assert!(place.abs_diff_eq(Vec3::X * -50.0, 0.001), "{place}");
        let mut piece = pulsing();
        let pulse = piece.pulse.as_mut().expect("a pulse");
        pulse.places = vec![[0.0, 0.0, 0.0, 600.0], [10.0, 0.0, 0.0, 0.0]];
        let place = setting(10.0).show_at(&piece, 5.0).placement.translation;
        assert!(place.abs_diff_eq(Vec3A::Z * 300.0, 0.001), "{place}");
    }

    #[test]
    fn chance_chooses_among_the_next_pieces() {
        let piece = ProjectilePiece {
            piece: 4,
            choices: 3,
            ..pulsing()
        };
        let mut chosen: Vec<_> = (0..40)
            .map(|seed| PieceSetting { seed, ..setting(1.0) }.choose(&piece))
            .collect();
        chosen.sort_unstable();
        chosen.dedup();
        assert_eq!(chosen, [4, 5, 6]);
    }

    #[test]
    fn a_whirl_goes_on_the_same_way_whenever_it_is_seen() {
        let piece = ProjectilePiece {
            whirl: Some(8.0),
            ..pulsing()
        };
        let at = |age| setting(age).turn_of(&piece);
        let (first, second) = (at(1.0).angle_between(at(2.0)), at(5.0).angle_between(at(6.0)));
        assert!(first > 0.0 && first.to_degrees() <= 8.0, "{first}");
        assert!((first - second).abs() < 0.1, "{first} {second}");
        assert_eq!(at(3.0), at(3.0));
    }

    #[test]
    fn a_piece_that_no_longer_spins_goes_on_getting_older() {
        let piece = ProjectilePiece {
            spin: [0.0, 5.0, 0.0],
            ..pulsing()
        };
        let at = |age| PieceSetting {
            spun: 9.0,
            ..setting(age)
        };
        assert_eq!(at(9.0).turn_of(&piece), at(40.0).turn_of(&piece));
        assert_eq!(at(9.0).turn_of(&piece), setting(9.0).turn_of(&piece));
        let played = |age| at(age).show(&piece).next().map(|shown| shown.played);
        assert_ne!(played(9.0), played(40.0));
    }
}
