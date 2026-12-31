use std::path::PathBuf;
use std::str::FromStr;

use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, Vec2, pos2,
};
use winit::keyboard::KeyCode;

use super::{GesturePicture, InvalidGesture};
use crate::command::HeldControls;
use crate::free_view::ViewKey;

const FIELD_SEPARATOR: char = ':';
const MODIFIER_SEPARATOR: char = '+';
const NUMBER_SEPARATOR: char = ',';
/// Pictures the mouse takes to go from one place to another.
const DRAG_PICTURES: u8 = 6;
/// Pictures after a click, so that the next one is not taken for its double.
const CLICK_PAUSE: usize = 24;

/// Something the player does in an editor, with the keys held meanwhile.
///
/// It is written as `click:640,360`, `double:640,360`, `move:640,360`, `drag:100,100:300,200`, `wheel:3`, `key:G`,
/// `text:0.5`, `keypad:1`, `file:copy.glb`, `wait:30`, `hold:30:jump` or `menu`, its keys and its buttons coming first, such as `shift+middle+drag:0,0:50,0`.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorGesture {
    modifiers: Modifiers,
    button: PointerButton,
    action: GestureAction,
}

#[derive(Debug, Clone, PartialEq)]
enum GestureAction {
    Move(Pos2),
    Click(Pos2),
    DoubleClick(Pos2),
    Drag { from: Pos2, to: Pos2 },
    Wheel(f32),
    Key(Key),
    Text(String),
    Keypad(ViewKey),
    File(PathBuf),
    Wait(usize),
    Hold(Box<HeldControls>),
    Menu,
}

impl EditorGesture {
    /// What happens during each of the pictures it takes.
    pub fn pictures(&self) -> Vec<GesturePicture> {
        let picture = |events: Vec<Event>| GesturePicture {
            modifiers: self.modifiers,
            events,
            ..GesturePicture::default()
        };
        let press = |pos: Pos2, pressed: bool| Event::PointerButton {
            pos,
            button: self.button,
            pressed,
            modifiers: self.modifiers,
        };
        let click = |place: Pos2| {
            [
                picture(vec![Event::PointerMoved(place)]),
                picture(vec![press(place, true)]),
                picture(vec![press(place, false)]),
            ]
        };
        let pause = |pictures: usize| std::iter::repeat_n(picture(Vec::new()), pictures);
        match &self.action {
            GestureAction::Move(place) => vec![picture(vec![Event::PointerMoved(*place)])],
            GestureAction::Click(place) => click(*place).into_iter().chain(pause(CLICK_PAUSE)).collect(),
            GestureAction::DoubleClick(place) => {
                let clicks = click(*place).into_iter().chain(click(*place));
                clicks.chain(pause(CLICK_PAUSE)).collect()
            }
            GestureAction::Drag { from, to } => {
                let steps = (1..=DRAG_PICTURES).map(|step| {
                    let share = f32::from(step) / f32::from(DRAG_PICTURES);
                    picture(vec![Event::PointerMoved(from.lerp(*to, share))])
                });
                let start = [
                    picture(vec![Event::PointerMoved(*from)]),
                    picture(vec![press(*from, true)]),
                ];
                let end = [picture(vec![press(*to, false)])];
                start
                    .into_iter()
                    .chain(steps)
                    .chain(end)
                    .chain(pause(CLICK_PAUSE))
                    .collect()
            }
            GestureAction::Wheel(notches) => vec![picture(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: Vec2::new(0.0, *notches),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers: self.modifiers,
            }])],
            GestureAction::Key(key) => [true, false]
                .map(|pressed| {
                    picture(vec![Event::Key {
                        key: *key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: self.modifiers,
                    }])
                })
                .into(),
            GestureAction::Text(text) => vec![picture(vec![Event::Text(text.clone())])],
            GestureAction::Keypad(key) => vec![GesturePicture {
                keypad: Some(*key),
                ..picture(Vec::new())
            }],
            GestureAction::File(path) => vec![GesturePicture {
                file: Some(path.clone()),
                ..picture(Vec::new())
            }],
            GestureAction::Wait(pictures) => pause(*pictures).collect(),
            GestureAction::Hold(held) => (0..held.ticks)
                .map(|_| GesturePicture {
                    held: held.ports,
                    ..picture(Vec::new())
                })
                .collect(),
            GestureAction::Menu => vec![GesturePicture {
                asks_menu: true,
                ..picture(Vec::new())
            }],
        }
    }
}

impl FromStr for EditorGesture {
    type Err = InvalidGesture;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (name, fields) = text.split_once(FIELD_SEPARATOR).unwrap_or((text, ""));
        let mut words: Vec<_> = name.split(MODIFIER_SEPARATOR).collect();
        let name = words.pop().unwrap_or_default();
        let mut modifiers = Modifiers::NONE;
        let mut button = PointerButton::Primary;
        for word in words {
            match word {
                "shift" => modifiers |= Modifiers::SHIFT,
                "alt" => modifiers |= Modifiers::ALT,
                "ctrl" => modifiers |= Modifiers::CTRL | Modifiers::COMMAND,
                "middle" => button = PointerButton::Middle,
                "right" => button = PointerButton::Secondary,
                _ => return Err(InvalidGesture::Key(word.to_owned())),
            }
        }
        let wrong = || InvalidGesture::Field(fields.to_owned());
        let action = match name {
            "move" => GestureAction::Move(place(fields).ok_or_else(wrong)?),
            "click" => GestureAction::Click(place(fields).ok_or_else(wrong)?),
            "double" => GestureAction::DoubleClick(place(fields).ok_or_else(wrong)?),
            "drag" => {
                let ends = fields.split_once(FIELD_SEPARATOR);
                let ends = ends.and_then(|(from, to)| place(from).zip(place(to)));
                let (from, to) = ends.ok_or_else(wrong)?;
                GestureAction::Drag { from, to }
            }
            "wheel" => GestureAction::Wheel(fields.parse().map_err(|_| wrong())?),
            "key" => {
                let key = Key::from_name(fields);
                GestureAction::Key(key.ok_or_else(|| InvalidGesture::Key(fields.to_owned()))?)
            }
            "text" => GestureAction::Text(fields.to_owned()),
            "keypad" => GestureAction::Keypad(keypad(fields).ok_or_else(wrong)?),
            "file" if !fields.is_empty() => GestureAction::File(fields.into()),
            "wait" => GestureAction::Wait(fields.parse().map_err(|_| wrong())?),
            "hold" => GestureAction::Hold(Box::new(fields.parse().map_err(|_| wrong())?)),
            "menu" => GestureAction::Menu,
            _ => return Err(InvalidGesture::Action(name.to_owned())),
        };
        Ok(Self {
            modifiers,
            button,
            action,
        })
    }
}

/// A place of the window, written as `640,360`.
fn place(text: &str) -> Option<Pos2> {
    let (x, y) = text.split_once(NUMBER_SEPARATOR)?;
    Some(pos2(x.parse().ok()?, y.parse().ok()?))
}

/// What a key of the keypad does, given what is written on it.
fn keypad(text: &str) -> Option<ViewKey> {
    ViewKey::of(match text {
        "0" => KeyCode::Numpad0,
        "1" => KeyCode::Numpad1,
        "2" => KeyCode::Numpad2,
        "3" => KeyCode::Numpad3,
        "4" => KeyCode::Numpad4,
        "5" => KeyCode::Numpad5,
        "6" => KeyCode::Numpad6,
        "7" => KeyCode::Numpad7,
        "8" => KeyCode::Numpad8,
        "9" => KeyCode::Numpad9,
        "." => KeyCode::NumpadDecimal,
        "+" => KeyCode::NumpadAdd,
        "-" => KeyCode::NumpadSubtract,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn gesture(text: &str) -> EditorGesture {
        text.parse().unwrap_or_else(|error| panic!("{text}: {error}"))
    }

    #[test]
    fn a_drag_goes_from_a_place_to_another_with_its_keys() {
        let gesture = gesture("shift+middle+drag:10,20:40,20");
        let pictures = gesture.pictures();
        assert!(
            pictures
                .iter()
                .all(|picture| picture.modifiers == Modifiers::SHIFT)
        );
        let presses = pictures.iter().flat_map(|picture| &picture.events);
        let presses: Vec<_> = presses
            .filter_map(|event| match event {
                Event::PointerButton {
                    pos, button, pressed, ..
                } => Some((*pos, *button, *pressed)),
                _ => None,
            })
            .collect();
        let middle = PointerButton::Middle;
        assert_eq!(
            presses,
            [
                (pos2(10.0, 20.0), middle, true),
                (pos2(40.0, 20.0), middle, false)
            ]
        );
    }

    #[test]
    fn a_text_that_is_no_gesture_is_refused() {
        let refused = |text: &str| text.parse::<EditorGesture>().expect_err(text);
        assert_eq!(refused("jump:3"), InvalidGesture::Action("jump".to_owned()));
        assert_eq!(refused("click:3"), InvalidGesture::Field("3".to_owned()));
        assert_eq!(refused("up+click:3,4"), InvalidGesture::Key("up".to_owned()));
        assert_eq!(refused("key:Nothing"), InvalidGesture::Key("Nothing".to_owned()));
    }

    #[test]
    fn a_key_of_the_keypad_goes_to_the_view() {
        let pictures = gesture("keypad:7").pictures();
        assert_eq!(pictures[0].keypad, Some(ViewKey::Top));
        assert_eq!(gesture("wait:3").pictures().len(), 3);
        assert_eq!(gesture("key:G").pictures().len(), 2);
        assert!(gesture("menu").pictures()[0].asks_menu);
        assert_eq!(gesture("hold:5:jump").pictures().len(), 5);
    }

    #[test]
    fn a_file_can_be_on_any_disc() {
        let pictures = gesture("file:E:/models/fox.glb").pictures();
        assert_eq!(pictures[0].file.as_deref(), Some(Path::new("E:/models/fox.glb")));
    }
}
