use std::collections::{BTreeMap, BTreeSet};

use capsule_model::animation::Interpolation;
use capsule_model::scene::PieceAnimation;
use capsule_modelling::movement::{KeyPlace, KeyProperty, KeySelection, Moment};
use egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};

use super::key_row::KeyRow;
use super::sheet_colours::{CHOSEN, KEY, KEY_LINE, UNPLAYED};

/// Half of the size of a key, in points.
const HALF_SIZE: f32 = 4.5;
/// Half of the size of a key that shows its colour.
const COLOUR_HALF_SIZE: f32 = 5.5;
/// Width of the line around a key that shows its colour, once it is chosen.
const CHOSEN_LINE: f32 = 2.0;

/// The keys that a line has at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct KeyMark {
    /// Whether any of them is chosen.
    pub(super) is_chosen: bool,
    /// How the values go to the next ones, or nothing when they do not all go the same way.
    pub(super) interpolation: Option<Interpolation>,
    /// The colour they change, or nothing when they do not change exactly one.
    pub(super) colour: Option<KeyProperty>,
}

impl KeyMark {
    /// The keys of a line, by their moments.
    pub(super) fn of(
        row: KeyRow,
        animation: &PieceAnimation,
        chosen: &KeySelection,
    ) -> BTreeMap<Moment, Self> {
        let mut marks: BTreeMap<Moment, Self> = BTreeMap::new();
        let mut colours: BTreeMap<Moment, BTreeSet<KeyProperty>> = BTreeMap::new();
        for (track, keys) in row.tracks(animation) {
            for key in &keys.keys {
                let moment = Moment(key.frame);
                let is_chosen = chosen.keys.contains(&KeyPlace { track, moment });
                let own = Self {
                    is_chosen,
                    interpolation: Some(key.interpolation),
                    colour: None,
                };
                let mark = marks.entry(moment).or_insert(own);
                mark.is_chosen |= is_chosen;
                mark.interpolation = mark.interpolation.filter(|way| *way == key.interpolation);
                if track.property.is_colour() {
                    colours.entry(moment).or_default().insert(track.property);
                }
            }
        }
        for (moment, colours) in colours {
            if let Some(mark) = marks.get_mut(&moment).filter(|_| colours.len() == 1) {
                mark.colour = colours.first().copied();
            }
        }
        marks
    }

    /// Draws it: a square holds its value, a lozenge goes straight, and a circle follows a curve.
    ///
    /// Those that the game does not follow are darker, and those that give a colour have it.
    pub(super) fn draw(self, painter: &Painter, centre: Pos2, is_played: bool, colour: Option<Color32>) {
        let fill = colour.unwrap_or(match (self.is_chosen, is_played) {
            (true, _) => CHOSEN,
            (false, true) => KEY,
            (false, false) => UNPLAYED,
        });
        let line = match colour {
            Some(_) if self.is_chosen => Stroke::new(CHOSEN_LINE, CHOSEN),
            Some(_) => Stroke::new(1.0, KEY),
            None => Stroke::new(1.0, KEY_LINE),
        };
        let half_size = if colour.is_some() {
            COLOUR_HALF_SIZE
        } else {
            HALF_SIZE
        };
        let shape = match self.interpolation {
            Some(Interpolation::Curve) => {
                painter.circle(centre, half_size, fill, line);
                return;
            }
            Some(Interpolation::Hold) => [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)]
                .map(|corner| centre + corner * half_size * SQUARE),
            Some(Interpolation::Linear) | None => {
                [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)]
                    .map(|corner| centre + corner * half_size)
            }
        };
        painter.add(Shape::convex_polygon(shape.into(), fill, line));
    }
}

/// Size of a square next to that of a circle that looks as large.
const SQUARE: f32 = 0.85;

#[cfg(test)]
mod tests {
    use capsule_model::animation::{Interpolation, Keyframe, Track, VectorTrack};
    use capsule_model::scene::MaterialProperty;

    use super::*;

    #[test]
    fn keys_that_change_a_single_colour_tell_it() {
        let track = |frames: &[f32]| Track {
            keys: frames
                .iter()
                .map(|frame| Keyframe {
                    frame: *frame,
                    value: 1.0,
                    arriving: 0.0,
                    leaving: 0.0,
                    interpolation: Interpolation::Linear,
                })
                .collect(),
        };
        let mut animation = PieceAnimation::default();
        let changed = animation.material_mut(2);
        changed.diffuse = VectorTrack {
            axes: [track(&[0.0, 5.0]), track(&[0.0, 5.0]), track(&[0.0])],
        }
        .into();
        changed.transparency = track(&[5.0]);
        changed.ambient = VectorTrack {
            axes: [track(&[0.0]), track(&[]), track(&[])],
        }
        .into();
        let marks = KeyMark::of(KeyRow::All, &animation, &KeySelection::default());
        let colour = KeyProperty::Material {
            material: 2,
            property: MaterialProperty::Diffuse,
        };
        let colours: Vec<_> = marks.values().map(|mark| mark.colour).collect();
        assert_eq!(colours, [None, Some(colour)]);
        let marks = KeyMark::of(KeyRow::Property(colour), &animation, &KeySelection::default());
        assert!(marks.values().all(|mark| mark.colour == Some(colour)));
    }
}
