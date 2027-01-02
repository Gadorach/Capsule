use super::*;
use capsule_model::scene::SceneFile;

#[derive(Clone, Copy)]
pub(super) enum Destination {
    Editor,
    Challenge,
    Versus,
    Selector,
    Collection,
    Story,
    Keyboard,
}

impl Destination {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Editor => "deck00_mdl.arc",
            Self::Challenge => "vsel01_mdl.arc",
            Self::Versus => "vsel00_mdl.arc",
            Self::Selector => "vsel01_mdl.arc",
            Self::Collection => "d002_mdl.arc",
            Self::Story => "story01_mdl.arc",
            Self::Keyboard => "entry00_mdl.arc",
        }
    }
    fn read(self, game: &Game) -> Result<SceneFile> {
        use crate::render::screen::menu_scene;
        let lib = &game.library;
        match self {
            Self::Editor => menu_scene(lib, self.name(), 174, garage::Desk::frames),
            Self::Challenge => menu_scene(lib, self.name(), 159, challenge::frames),
            Self::Versus => menu_scene(lib, self.name(), 159, versus_room::frames),
            Self::Selector => menu_scene(
                lib,
                self.name(),
                story::choice::Panel::LAST,
                story::choice::Panel::frames,
            ),
            Self::Story => menu_scene(lib, self.name(), 10, |_| 1),
            Self::Collection => menu_scene(lib, self.name(), 48, collection::Board::frames),
            Self::Keyboard => menu_scene(lib, self.name(), 28, keyboard::Art::frames),
        }
    }
    pub(super) fn load(self, game: &Game, ui: &mut Ui) -> Result<SceneFile> {
        if let Some((name, file)) = ui.next_menu.take()
            && name == self.key()
        {
            return Ok(file);
        }
        self.read(game)
    }
    fn key(self) -> &'static str {
        // Challenge and the selector use different subsets of vsel01.
        if matches!(self, Self::Challenge) {
            "challenge"
        } else {
            self.name()
        }
    }
}

// The title opens the main modes through a pale flash. Interior pages
// and returns to the desk usually cross black. Keep the old scene alive
// until its last frame, without allocating a copy of the framebuffer.
#[derive(Clone, Copy)]
pub(super) enum Fade {
    Black(u32),
    Light(u32),
}

impl Fade {
    /// Never pass active GL objects or a mutable save to the worker. An
    /// unknown destination, a low heap or an edited archive loads inline
    /// in the destination after the previous menu has been dropped.
    pub(super) fn towards(
        self,
        ui: &mut Ui,
        game: &Game,
        next: Option<Destination>,
        draw: impl FnMut(&mut Ui, u32) -> Result<()>,
    ) -> Result<()> {
        ui.next_menu = None;
        #[cfg(target_os = "vita")]
        let next = next.filter(|_| crate::diagnostics::heap_mb() >= 96);
        let Some(next) = next else {
            return self.leave(ui, draw);
        };
        let key = capsule_content::asset::AssetReference::whole(next.name().to_owned().try_into()?);
        if !crate::game::stock_model(&game.library, &key)? {
            return self.leave(ui, draw);
        }
        std::thread::scope(|scope| {
            let start = micros();
            let worker = std::thread::Builder::new()
                .stack_size(2 << 20)
                .spawn_scoped(scope, move || next.read(game));
            self.leave(ui, draw)?;
            let faded = micros();
            if let Ok(worker) = worker {
                let result = worker.join().map_err(|_| anyhow::anyhow!("Menu loader failed"))?;
                if let Ok(file) = result {
                    ui.next_menu = Some((next.key(), file));
                    checkpoint!(
                        "Menu fade: {} fade_us={} wait_us={}",
                        next.name(),
                        faded - start,
                        micros() - faded
                    );
                }
            }
            Ok(())
        })
    }
    fn ticks(self) -> u32 {
        match self {
            Self::Black(n) | Self::Light(n) => n,
        }
    }
    pub(super) fn colour(self, step: u32, leaving: bool) -> [u8; 4] {
        let ticks = self.ticks();
        let level = if leaving { step } else { ticks - step };
        let shade = if matches!(self, Self::Light(_)) { 224 } else { 0 };
        [shade, shade, shade, (255 * level / ticks) as u8]
    }
    pub(super) fn enter(self, ui: &mut Ui, draw: impl FnMut(&mut Ui, u32) -> Result<()>) -> Result<()> {
        self.play(ui, false, draw)
    }
    pub(super) fn leave(self, ui: &mut Ui, draw: impl FnMut(&mut Ui, u32) -> Result<()>) -> Result<()> {
        self.play(ui, true, draw)
    }
    pub(super) fn play(
        self,
        ui: &mut Ui,
        leaving: bool,
        mut draw: impl FnMut(&mut Ui, u32) -> Result<()>,
    ) -> Result<()> {
        let ticks = self.ticks();
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        let sample = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("select_force");
        for step in 1..=ticks {
            ui.begin();
            draw(ui, step)?;
            ui.veil(self.colour(step, leaving));
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if sample && (step == 1 || step == ticks / 2 || step == ticks) {
                let direction = if leaving { "out" } else { "in" };
                screenshot(ui, &format!("fade-{direction}-{ticks}-{step}.ppm"))?;
            }
            ui.finish();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions_are_monotonic_and_meet_on_the_same_colour() {
        for fade in [
            Fade::Black(8),
            Fade::Black(16),
            Fade::Light(32),
            Fade::Black(30),
            Fade::Black(60),
        ] {
            let n = fade.ticks();
            assert_eq!(fade.colour(0, false)[3], 255);
            assert_eq!(fade.colour(n, false)[3], 0);
            for t in 1..=n {
                assert_eq!(fade.colour(t, true), fade.colour(n - t, false));
                assert!(fade.colour(t, true)[3] > fade.colour(t - 1, true)[3]);
            }
        }
    }
}
