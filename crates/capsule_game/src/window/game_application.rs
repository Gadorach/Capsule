use std::path::PathBuf;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::{GameWindow, WindowSetup};

/// Wait before the next try when the window cannot be drawn on.
const HIDDEN_WAIT: Duration = Duration::from_millis(50);

/// Opens the window when the system is ready, and passes it what happens.
#[derive(Debug)]
pub struct GameApplication {
    /// What the window needs, until it is open.
    setup: Option<WindowSetup>,
    window: Option<GameWindow>,
    failure: Option<anyhow::Error>,
}

impl GameApplication {
    /// Waits for the system to be ready.
    pub const fn new(setup: WindowSetup) -> Self {
        Self {
            setup: Some(setup),
            window: None,
            failure: None,
        }
    }

    /// How the game ended, and the program that comes after this one if the player asks for it.
    ///
    /// # Errors
    /// Fails when something stopped the game before the player did.
    pub fn finish(mut self) -> anyhow::Result<Option<PathBuf>> {
        let next = self.window.as_mut().and_then(GameWindow::close);
        self.failure.map_or(Ok(next), Err)
    }

    fn stop(&mut self, event_loop: &ActiveEventLoop, failure: anyhow::Error) {
        self.failure = Some(failure);
        event_loop.exit();
    }
}

impl ApplicationHandler for GameApplication {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(setup) = self.setup.take() else {
            return;
        };
        match GameWindow::open(event_loop, setup) {
            Ok(window) => self.window = Some(window),
            Err(error) => self.stop(event_loop, error),
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(window)) = (cause, &self.window) {
            window.request_picture();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        let Some(window) = &mut self.window else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                if window.quit() {
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => match window.draw() {
                Ok(outcome) if outcome.is_over => event_loop.exit(),
                Ok(outcome) if outcome.is_visible => {
                    event_loop.set_control_flow(ControlFlow::Wait);
                    window.request_picture();
                }
                Ok(_) => event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + HIDDEN_WAIT)),
                Err(error) => self.stop(event_loop, error),
            },
            event => window.on_event(&event),
        }
    }
}
