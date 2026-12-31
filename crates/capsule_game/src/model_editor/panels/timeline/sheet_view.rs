use capsule_model::scene::PieceAnimation;
use capsule_modelling::movement::{KeySelection, Moment};
use egui::{Pos2, Rangef, Rect};

use super::key_row::KeyRow;
use super::sheet_scale::SheetScale;

/// Greatest distance between the mouse and the key it takes, in points.
const REACH: f32 = 7.0;

/// The lines that are seen, and where they are.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SheetView {
    /// Where the frames are.
    pub(super) scale: SheetScale,
    /// The lines, from top to bottom.
    pub(super) rows: Vec<(KeyRow, Rangef)>,
}

impl SheetView {
    /// The keys that are under the mouse, if there is any.
    pub(super) fn under(&self, animation: &PieceAnimation, mouse: Pos2) -> Option<KeySelection> {
        let (row, _) = self.rows.iter().find(|(_, range)| range.contains(mouse.y))?;
        let tracks = row.tracks(animation);
        let moments = tracks.flat_map(|(_, track)| track.keys.iter().map(|key| Moment(key.frame)));
        let away = |moment: &Moment| (self.scale.place(moment.0) - mouse.x).abs();
        let nearest = moments.min_by(|first, second| away(first).total_cmp(&away(second)));
        let nearest = nearest.filter(|moment| away(moment) <= REACH)?;
        Some(KeySelection::of(animation, |key| {
            row.has(key) && key.moment == nearest
        }))
    }

    /// The keys that are in a rectangle.
    pub(super) fn inside(&self, animation: &PieceAnimation, area: Rect) -> KeySelection {
        let [first, last] = [area.left(), area.right()].map(|place| Moment(self.scale.frame(place)));
        let rows: Vec<_> = self
            .rows
            .iter()
            .filter(|(_, range)| range.intersects(area.y_range()))
            .collect();
        KeySelection::of(animation, |key| {
            (first..=last).contains(&key.moment) && rows.iter().any(|(row, _)| row.has(key))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use capsule_model::animation::{Interpolation, JointTracks, Keyframe};
    use capsule_modelling::movement::KeyOwner;
    use egui::pos2;

    use super::super::sheet_span::SheetSpan;
    use super::*;

    #[test]
    fn keys_are_taken_from_their_line() {
        let key = |frame| Keyframe {
            frame,
            value: 0.0,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Curve,
        };
        let mut tracks = JointTracks::default();
        tracks.scale.axes[0].keys = vec![key(2.0), key(8.0)];
        let animation = PieceAnimation {
            length: 10.0,
            joints: BTreeMap::from([(0, tracks.clone()), (1, tracks)]),
            ..PieceAnimation::default()
        };
        let row = |position: f32| Rangef::new(position * 10.0, position * 10.0 + 10.0);
        let view = SheetView {
            scale: SheetScale {
                span: SheetSpan::whole(10.0),
                range: Rangef::new(0.0, 100.0),
            },
            rows: vec![
                (KeyRow::All, row(0.0)),
                (KeyRow::Owner(KeyOwner::Joint(1)), row(1.0)),
            ],
        };
        let count = |x, y| view.under(&animation, pos2(x, y)).map(|keys| keys.keys.len());
        assert_eq!(count(22.0, 5.0), Some(2));
        assert_eq!(count(22.0, 15.0), Some(1));
        assert_eq!(count(50.0, 15.0), None);
        let area = Rect::from_min_max(pos2(0.0, 12.0), pos2(100.0, 18.0));
        assert_eq!(view.inside(&animation, area).keys.len(), 2);
    }
}
