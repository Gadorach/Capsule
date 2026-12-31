use egui::{
    Area, Color32, CursorIcon, Id, Key, Order, Painter, PointerButton, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use glam::Vec3;

use super::space::{Handle, PieceHandles};
use crate::screen::{ScreenPiece, SeenPiece};

const SELECTED: Stroke = Stroke {
    width: 2.0,
    color: Color32::from_rgb(255, 176, 32),
};
const HOVERED: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_rgb(120, 200, 255),
};
/// Points a piece moves by when an arrow is pressed, then when it is with the key of the large steps.
const STEPS: [f32; 2] = [1.0, 10.0];
/// Arrows, and the way each one goes.
const ARROWS: [(Key, Vec2); 4] = [
    (Key::ArrowLeft, Vec2::new(-1.0, 0.0)),
    (Key::ArrowRight, Vec2::new(1.0, 0.0)),
    (Key::ArrowUp, Vec2::new(0.0, -1.0)),
    (Key::ArrowDown, Vec2::new(0.0, 1.0)),
];

/// The picture of the game, whose pieces the mouse takes.
#[derive(Debug, Clone, Copy)]
pub struct PictureCanvas<'a> {
    /// Where it is.
    pub picture: Rect,
    /// The pieces, from the first one drawn to the last one.
    pub pieces: &'a [SeenPiece],
    /// The one that is shown in the list under the mouse.
    pub pointed: Option<&'a ScreenPiece>,
    /// The handles of the selected piece.
    pub handles: Option<&'a PieceHandles>,
    /// The one that the mouse holds, the pieces and the arrows being left alone until it drops it.
    pub held: Option<Handle>,
}

/// What the mouse and the arrows do on the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasTouch {
    /// The place of the selected piece changes by this much.
    Moved(Vec3),
    /// The mouse takes a handle of the selected piece at a place of the window.
    Taken(Handle, Pos2),
}

impl PictureCanvas<'_> {
    /// Follows the mouse and the arrows.
    pub fn show(&self, ui: &Ui, selected: &mut Option<ScreenPiece>) -> Option<CanvasTouch> {
        let area = Area::new(Id::unique("edited picture"))
            .order(Order::Background)
            .fixed_pos(self.picture.min)
            .constrain(false);
        let area = area.show(ui.ctx(), |ui| {
            let response = ui.allocate_rect(self.picture, Sense::click_and_drag());
            let handle_at = |place: Option<Pos2>| self.handles?.at(place?);
            let handle = self.held.or_else(|| handle_at(response.hover_pos()));
            // What is under a handle is not what the mouse takes.
            let place = response.hover_pos().filter(|_| handle.is_none());
            let place = place.map(|place| self.share(place));
            let hovered = place.and_then(|place| self.next_at(place, selected.as_ref()));
            let hovered = hovered.map(|piece| &piece.piece).or(self.pointed);
            self.outline(ui.painter(), hovered, HOVERED);
            self.outline(ui.painter(), selected.as_ref(), SELECTED);
            if let Some(handles) = self.handles {
                handles.paint(ui.painter(), handle);
            }
            if handle.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if self.held.is_some() || (response.clicked() && handle.is_some()) {
                return None;
            }
            let origin = ui.input(|input| input.pointer.press_origin());
            let origin = origin.filter(|_| response.drag_started_by(PointerButton::Primary));
            if let Some((handle, origin)) = handle_at(origin).zip(origin) {
                return Some(CanvasTouch::Taken(handle, origin));
            }
            let moved = self.follow(ui, &response, selected);
            let piece = self.find(selected.as_ref()?)?;
            (moved != Vec2::ZERO).then(|| CanvasTouch::Moved(piece.stride(self.shares(moved))))
        });
        area.inner
    }

    /// Selects what the mouse takes, and tells by how many points the selected piece moves.
    fn follow(&self, ui: &Ui, response: &Response, selected: &mut Option<ScreenPiece>) -> Vec2 {
        if response.clicked()
            && let Some(place) = response.interact_pointer_pos()
        {
            let next = self.next_at(self.share(place), selected.as_ref());
            *selected = next.map(|piece| piece.piece.clone());
        }
        if response.drag_started()
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            let origin = self.share(origin);
            let is_held = selected.as_ref().and_then(|name| self.find(name));
            if !is_held.is_some_and(|piece| piece.covers(origin)) {
                *selected = self.next_at(origin, None).map(|piece| piece.piece.clone());
            }
        }
        if ui.memory(|memory| memory.focused().is_some()) {
            return response.drag_delta();
        }
        let arrows = ui.input(|input| {
            let step = STEPS[usize::from(input.modifiers.shift)];
            let pressed = ARROWS
                .iter()
                .map(|(key, way)| *way * input.num_presses(*key) as f32);
            pressed.fold(Vec2::ZERO, |sum, way| sum + way) * step
        });
        response.drag_delta() + arrows
    }

    /// The smallest piece at a place, or the next one when the smaller ones have been selected already.
    ///
    /// The pieces of the files come after those that the contents add, which can hide smaller ones.
    fn next_at(&self, place: glam::Vec2, selected: Option<&ScreenPiece>) -> Option<&SeenPiece> {
        let mut found: Vec<_> = self.pieces.iter().filter(|piece| piece.covers(place)).collect();
        // Among those of the same size, the last one drawn hides the others.
        found.reverse();
        found.sort_by(|first, second| {
            let is_of_file = |piece: &SeenPiece| piece.piece.of_file().is_some();
            let kinds = is_of_file(first).cmp(&is_of_file(second));
            kinds.then_with(|| first.extent().total_cmp(&second.extent()))
        });
        let known = found.iter().position(|piece| Some(&piece.piece) == selected);
        let next = known.map_or(0, |known| (known + 1) % found.len());
        found.get(next).copied()
    }

    fn find(&self, name: &ScreenPiece) -> Option<&SeenPiece> {
        self.pieces.iter().find(|piece| piece.piece == *name)
    }

    fn outline(&self, painter: &Painter, name: Option<&ScreenPiece>, stroke: Stroke) {
        let named = self.pieces.iter().filter(|piece| Some(&piece.piece) == name);
        for piece in named {
            let corners = piece.corners().map(|corner| self.point(corner));
            let around = Rect::from_min_max(corners[0], corners[1]);
            painter.rect_stroke(around, 0.0, stroke, StrokeKind::Outside);
        }
    }

    /// A place in shares of the picture.
    fn share(&self, place: Pos2) -> glam::Vec2 {
        self.shares(place - self.picture.min)
    }

    fn shares(&self, points: Vec2) -> glam::Vec2 {
        let shares = points / self.picture.size();
        glam::Vec2::new(shares.x, shares.y)
    }

    fn point(&self, share: glam::Vec2) -> Pos2 {
        self.picture.min + Vec2::new(share.x, share.y) * self.picture.size()
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use glam::Vec2 as Share;

    use super::*;
    use crate::screen::PieceName;

    fn piece(position: usize, side: f32) -> SeenPiece {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let corners = [
            Share::ZERO,
            Share::new(side, 0.0),
            Share::new(0.0, side),
            Share::splat(side),
        ];
        SeenPiece {
            piece: PieceName::new(&file, position).into(),
            triangles: vec![
                [corners[0], corners[1], corners[2]],
                [corners[1], corners[3], corners[2]],
            ],
            strides: [Vec3::X, Vec3::NEG_Y],
            grip: None,
        }
    }

    #[test]
    fn the_pieces_of_a_place_are_taken_one_after_the_other() {
        let pieces = [piece(0, 1.0), piece(1, 0.5), piece(2, 0.5)];
        let canvas = PictureCanvas {
            picture: Rect::from_min_size(Pos2::new(100.0, 0.0), Vec2::new(200.0, 100.0)),
            pieces: &pieces,
            pointed: None,
            handles: None,
            held: None,
        };
        let place = canvas.share(Pos2::new(120.0, 10.0));
        assert_eq!(place, Share::splat(0.1));
        let next = |selected: Option<&SeenPiece>| {
            let next = canvas.next_at(place, selected.map(|piece| &piece.piece));
            next.and_then(|piece| piece.piece.of_file())
                .map(|name| name.piece)
        };
        assert_eq!(next(None), Some(2));
        assert_eq!(next(Some(&pieces[2])), Some(1));
        assert_eq!(next(Some(&pieces[1])), Some(0));
        assert_eq!(next(Some(&pieces[0])), Some(2));
        assert_eq!(canvas.next_at(Share::splat(2.0), None), None);
        let added = SeenPiece {
            piece: ScreenPiece::Added("globe".to_owned()),
            ..piece(0, 0.8)
        };
        let pieces = [piece(0, 1.0), added.clone(), piece(1, 0.5)];
        let canvas = PictureCanvas {
            pieces: &pieces,
            ..canvas
        };
        assert_eq!(canvas.next_at(place, None), Some(&pieces[1]));
        assert_eq!(canvas.next_at(place, Some(&added.piece)), Some(&pieces[2]));
        assert_eq!(canvas.point(Share::splat(0.5)), Pos2::new(200.0, 50.0));
    }
}
