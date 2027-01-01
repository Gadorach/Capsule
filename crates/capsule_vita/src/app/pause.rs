//! Battle pause timing and choices from battle_lead.toml and battle_pause.rhai.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Resume,
    GiveUp,
    Quit,
}

#[derive(Default)]
struct Pause {
    tick: u32,
    choice: usize,
    accepted: Option<u32>,
}

impl Pause {
    fn update(&mut self, buttons: u32, mut sound: impl FnMut(i64)) -> Option<Answer> {
        self.tick += 1;
        if let Some(age) = self.accepted.as_mut() {
            *age += 1;
            if *age >= 60 {
                return Some([Answer::Resume, Answer::GiveUp][self.choice]);
            }
        } else if buttons & START != 0 {
            return Some(Answer::Resume);
        } else if buttons & CIRCLE != 0 {
            // Keep the Vita shortcut for leaving a test battle.
            return Some(Answer::GiveUp);
        } else if self.tick > 30 {
            let old = self.choice;
            if buttons & DOWN != 0 {
                self.choice = 1;
            } else if buttons & UP != 0 {
                self.choice = 0;
            }
            if self.choice != old {
                sound(0x77);
            }
            if buttons & CROSS != 0 {
                self.accepted = Some(0);
                sound(0x7a);
            }
        }
        None
    }
}

pub(super) fn show(
    scene: &Frame,
    world: &mut World,
    ui: &mut Ui,
    pad: &mut Pad,
    exchange: &Exchange,
    workers: &mut usize,
    available: usize,
) -> Result<Answer> {
    let mut pause = Pause::default();
    let mut repeat = menu::Repeat::default();
    exchange.pause_sound(0x70);
    let mut fade = None;
    let mut changed = false;
    loop {
        ui.begin();
        world.draw(scene);
        world.pause(pause.tick, 0, pause.choice, pause.accepted);
        if changed {
            ui.centred(480., 492., 23., &format!("Simulation threads: {workers}"), GOLD);
        }
        if let Some(start) = fade {
            let age = pause.tick - start;
            ui.overlay([0, 0, 0, (age * 255 / 60) as u8]);
            if age == 60 {
                ui.finish();
                return Ok(Answer::GiveUp);
            }
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("pause")
            && matches!(pause.tick, 12 | 32 | 45 | 52 | 60 | 140)
        {
            screenshot(ui, &format!("pause-{}-{}.ppm", scene.timing.ticks, pause.tick))?;
        }
        ui.finish();
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(Answer::Quit);
        }
        if fade.is_some() {
            pause.tick += 1;
            continue;
        }
        if pad.pressed & TRIANGLE != 0 && pause.accepted.is_none() {
            *workers = if *workers == 1 { available } else { 1 };
            changed = true;
            checkpoint!("Simulation threads={workers}");
        }
        let buttons = pad.pressed | repeat.read(pad);
        match pause.update(buttons, |id| exchange.pause_sound(id)) {
            Some(Answer::GiveUp) => {
                exchange.pause_fade(60);
                fade = Some(pause.tick);
            }
            Some(answer) => {
                pad.reserved |= pad.raw;
                pad.held = 0;
                pad.pressed = 0;
                return Ok(answer);
            }
            None => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices_clamp_and_blink_before_giving_up() {
        let mut pause = Pause::default();
        let mut sounds = Vec::new();
        let mut step = |buttons| pause.update(buttons, |s| sounds.push(s));
        for _ in 0..30 {
            assert_eq!(step(DOWN | CROSS), None);
        }
        for button in [UP, DOWN, DOWN, UP, DOWN | CROSS] {
            assert_eq!(step(button), None);
        }
        for _ in 1..60 {
            assert_eq!(step(UP | START), None);
        }
        assert_eq!(step(0), Some(Answer::GiveUp));
        assert_eq!(sounds, [0x77, 0x77, 0x77, 0x7a]);
    }
    #[test]
    fn start_resumes_from_either_row_even_during_opening() {
        let mut pause = Pause::default();
        assert_eq!(pause.update(START, |_| ()), Some(Answer::Resume));
        pause.tick = 31;
        pause.update(DOWN, |_| ());
        assert_eq!(pause.update(START, |_| ()), Some(Answer::Resume));
    }
}
