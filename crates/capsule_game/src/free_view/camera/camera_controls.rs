use capsule_modelling::view::{OrbitCamera, ViewSide};
use egui::{PointerButton, Response, Ui};
use glam::Vec2;

use super::ViewKey;

/// Points the wheel scrolls by at each notch.
const NOTCH: f32 = 50.0;
/// Points the mouse moves by to come as close as with a notch of the wheel.
const DRAG_NOTCH: f32 = 20.0;
/// Points the mouse would move by to turn as much as a key does.
const KEY_TURN: f32 = 32.0;

/// What a key asks the camera to show the whole of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRequest {
    /// What is selected.
    Selection,
    /// Everything.
    Everything,
}

/// Turns, moves and brings the camera closer as the mouse does on the view.
pub fn follow_mouse(ui: &Ui, response: &Response, camera: &mut OrbitCamera) {
    let modifiers = ui.input(|input| input.modifiers);
    let turns = response.dragged_by(PointerButton::Middle)
        || (modifiers.alt && response.dragged_by(PointerButton::Primary));
    if turns {
        let moved = response.drag_delta();
        let moved = Vec2::new(moved.x, moved.y);
        if modifiers.shift {
            camera.pan(moved, response.rect.height());
        } else if modifiers.command {
            camera.zoom(-moved.y / DRAG_NOTCH);
        } else {
            camera.orbit(moved);
        }
    }
    if response.contains_pointer() {
        let (scrolled, spread) = ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
        camera.zoom(scrolled / NOTCH);
        camera.enlarge(spread);
    }
}

/// Does what a key of the keypad asks the camera, and gives what it has to show the whole of.
///
/// `is_opposite` is whether the key looks from the side across the one it is for.
pub fn follow_key(key: ViewKey, is_opposite: bool, camera: &mut OrbitCamera) -> Option<FrameRequest> {
    let mut look = |side: ViewSide| camera.look_from(if is_opposite { side.opposite() } else { side });
    match key {
        ViewKey::Front => look(ViewSide::Front),
        ViewKey::Right => look(ViewSide::Right),
        ViewKey::Top => look(ViewSide::Top),
        ViewKey::Opposite => {
            if let Some(side) = camera.side() {
                camera.look_from(side.opposite());
            }
        }
        ViewKey::Flat => camera.toggle_flat(),
        ViewKey::Frame => return Some(FrameRequest::Selection),
        ViewKey::FrameAll => return Some(FrameRequest::Everything),
        ViewKey::TurnLeft => camera.orbit(Vec2::X * KEY_TURN),
        ViewKey::TurnRight => camera.orbit(Vec2::NEG_X * KEY_TURN),
        ViewKey::TurnUp => camera.orbit(Vec2::Y * KEY_TURN),
        ViewKey::TurnDown => camera.orbit(Vec2::NEG_Y * KEY_TURN),
        ViewKey::Closer => camera.zoom(1.0),
        ViewKey::Farther => camera.zoom(-1.0),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_turns_the_camera_or_asks_what_to_frame() {
        let mut camera = OrbitCamera::default();
        assert_eq!(follow_key(ViewKey::Top, false, &mut camera), None);
        assert_eq!(camera.side(), Some(ViewSide::Top));
        assert_eq!(follow_key(ViewKey::Top, true, &mut camera), None);
        assert_eq!(camera.side(), Some(ViewSide::Bottom));
        assert_eq!(follow_key(ViewKey::Opposite, false, &mut camera), None);
        assert_eq!(camera.side(), Some(ViewSide::Top));
        let before = camera;
        assert_eq!(
            follow_key(ViewKey::Frame, false, &mut camera),
            Some(FrameRequest::Selection)
        );
        assert_eq!(
            follow_key(ViewKey::FrameAll, false, &mut camera),
            Some(FrameRequest::Everything)
        );
        assert_eq!(camera, before);
    }
}
