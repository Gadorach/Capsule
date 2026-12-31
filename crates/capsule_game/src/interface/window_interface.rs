use std::fmt;

use capsule_render::device::GraphicsDevice;
use capsule_render::renderer::DrawTarget;
use capsule_screen::input::ScreenButton;
use egui::{Event, Key, Modifiers, Popup, Ui, ViewportId};
use egui_winit::State;
use wgpu::{CommandEncoder, TextureFormat};
use winit::event::WindowEvent;
use winit::window::Window;

use super::InterfacePainter;

/// Menus of a window, used with the mouse, the keyboard and the gamepads.
pub struct WindowInterface {
    painter: InterfacePainter,
    state: State,
    /// The keys that stand for the buttons of the gamepads since the last picture.
    pressed: Vec<Key>,
}

impl WindowInterface {
    /// Prepares the menus of a window.
    pub fn new(window: &Window, graphics: &GraphicsDevice, format: TextureFormat) -> Self {
        let painter = InterfacePainter::new(graphics, format);
        let limits = graphics.device.limits();
        let state = State::new(
            painter.context().clone(),
            ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(limits.max_texture_dimension_2d as usize),
        );
        Self {
            painter,
            state,
            pressed: Vec::new(),
        }
    }

    /// Follows what happens to the window.
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) {
        // The answer tells when to draw again, which the game always does.
        let _ = self.state.on_window_event(window, event);
    }

    /// Whether the keys only concern the menus, because a text is being typed or a list is open.
    pub fn takes_keys(&self) -> bool {
        let context = self.painter.context();
        context.text_edit_focused() || Popup::is_any_open(context)
    }

    /// Uses the menus with a button of a gamepad, and tells whether the player asks to leave them.
    pub fn press(&mut self, button: ScreenButton) -> bool {
        let context = self.painter.context();
        let has_focus = context.memory(|memory| memory.focused().is_some());
        let key = match button {
            ScreenButton::Confirm => Key::Enter,
            ScreenButton::Cancel if self.takes_keys() => Key::Escape,
            ScreenButton::Cancel => return true,
            // The first press shows where the player is.
            _ if !has_focus => Key::Tab,
            ScreenButton::Up => Key::ArrowUp,
            ScreenButton::Down => Key::ArrowDown,
            ScreenButton::Left => Key::ArrowLeft,
            ScreenButton::Right => Key::ArrowRight,
            _ => return false,
        };
        self.pressed.push(key);
        false
    }

    /// Draws menus over a picture, `content` adding what they contain.
    pub fn draw(
        &mut self,
        window: &Window,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        target: DrawTarget,
        content: impl FnMut(&mut Ui),
    ) {
        let mut input = self.state.take_egui_input(window);
        let events = self.pressed.drain(..).flat_map(|key| {
            [true, false].map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
        });
        input.events.extend(events);
        let output = self.painter.draw(graphics, encoder, target, input, content);
        self.state.handle_platform_output(window, output);
    }
}

impl fmt::Debug for WindowInterface {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WindowInterface")
            .field("painter", &self.painter)
            .finish_non_exhaustive()
    }
}
