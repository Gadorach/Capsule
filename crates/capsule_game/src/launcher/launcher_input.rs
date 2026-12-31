use egui::{Event, EventFilter, Id, Key, Sense, Ui};

/// Name of what takes the keys while nothing is written.
const KEYS: &str = "launcher keys";
/// Points the wheel goes through for a line.
const WHEEL_STEP: f32 = 40.0;

/// What the player does with the keys and with the gamepads, which are the same here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LauncherInput {
    /// Lines the player goes down by.
    pub down: i32,
    /// Choices the player goes to the right by.
    pub right: i32,
    /// Whether the player uses what is chosen.
    pub is_confirmed: bool,
    /// Whether the mouse has moved, and shows what is chosen.
    pub is_pointed: bool,
    /// Lines the wheel goes down by.
    pub wheel: i32,
}

impl LauncherInput {
    /// Reads what has been done since the last picture.
    pub fn read(ui: &Ui) -> Self {
        let id = Id::unique(KEYS);
        // A gamepad chooses something first when nothing has the keys, and its first press would be lost.
        ui.interact(ui.max_rect(), id, Sense::focusable_noninteractive());
        ui.memory_mut(|memory| {
            memory.request_focus(id);
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        });
        ui.input(|input| {
            let mut read = Self {
                is_pointed: input.pointer.is_moving(),
                wheel: (-input.smooth_scroll_delta().y / WHEEL_STEP).round() as i32,
                ..Self::default()
            };
            for event in &input.events {
                read.hear(event);
            }
            read
        })
    }

    fn hear(&mut self, event: &Event) {
        let Event::Key {
            key,
            pressed: true,
            repeat,
            ..
        } = event
        else {
            return;
        };
        match key {
            Key::ArrowUp => self.down -= 1,
            Key::ArrowDown => self.down += 1,
            Key::ArrowLeft => self.right -= 1,
            Key::ArrowRight => self.right += 1,
            // A key that is kept down uses what is chosen once.
            Key::Enter | Key::Space => self.is_confirmed |= !repeat,
            _ => {}
        }
    }
}
