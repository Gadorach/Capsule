//! The narrated illustrations between the Story movie and the first mission.
use super::*;

#[derive(Deserialize)]
struct Layout {
    music: u32,
    field_of_view: f32,
    fade: u32,
    reveal: u32,
    speaker: i64,
    parts: Vec<Part>,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
    fit: Option<String>,
    #[serde(default)]
    shown: bool,
    #[serde(skip)]
    opacity: u32,
}
#[derive(Deserialize)]
struct Step {
    wait: u32,
    voice: Option<i64>,
    show: Option<usize>,
    hide: Option<usize>,
}

impl Layout {
    fn load() -> Result<Self> {
        let screen: toml::Table = toml::from_str(include_str!(
            "../../../../../../content/definitions/screens/prologue.toml"
        ))?;
        let mut layout: Self = screen["values"].clone().try_into()?;
        for part in &mut layout.parts {
            if part.shown {
                part.opacity = layout.reveal;
            }
        }
        Ok(layout)
    }
    fn advance(&mut self) {
        for part in &mut self.parts {
            part.opacity = if part.shown {
                (part.opacity + 1).min(self.reveal)
            } else {
                part.opacity.saturating_sub(1)
            };
        }
    }
    fn draw(&self, art: &Pieces) {
        let camera = |aspect| opengl::perspective(self.field_of_view.to_radians(), aspect, 1., 3000.);
        for part in &self.parts {
            if part.opacity == 0 {
                continue;
            }
            let aspect = if part.fit.as_deref() == Some("stretched") {
                4. / 3.
            } else {
                ASPECT
            };
            let place = Affine3A::from_translation(Vec3::from_array(part.place));
            let alpha = part.opacity as f32 / self.reveal as f32;
            if part.opacity == self.reveal {
                art.draw(part.piece, 0, place, camera(aspect), false);
            } else {
                art.paint(part.piece, 0, place, camera(aspect), false, [1., 1., 1., alpha]);
            }
        }
    }
}

fn pictures(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<bool> {
    let mut layout = Layout::load()?;
    let parts = layout.parts.iter().map(|p| p.piece).collect();
    let scene = screen::selected_scene(&game.library, "story02_mdl.arc", &parts)?;
    ensure!(
        layout.parts.iter().all(|part| part.piece < scene.pieces.len()),
        "Incomplete Story prologue"
    );
    let art = Pieces::new(scene, |id| usize::from(parts.contains(&id)));
    audio.music(&game.library, layout.music, 1.);
    let mut step = 0;
    let mut wait = layout.steps[0].wait;
    let mut leaving = None;
    let mut tick = 0u32;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        tick += 1;
        layout.advance();
        if tick > layout.fade && leaving.is_none() {
            wait -= 1;
            if wait == 0 {
                let next = &layout.steps[step];
                if let Some(n) = next.voice {
                    let requested = audio.voice(&game.library, layout.speaker, n);
                    checkpoint!(
                        "Prologue: tick {tick}, voice {}:{n}, queued={requested}",
                        layout.speaker
                    );
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("prologue") {
                        ensure!(requested, "Prologue voice {n}");
                    }
                }
                if let Some(i) = next.show {
                    layout.parts[i].shown = true;
                }
                if let Some(i) = next.hide {
                    layout.parts[i].shown = false;
                }
                step += 1;
                if let Some(next) = layout.steps.get(step) {
                    wait = next.wait;
                }
            }
            if step == layout.steps.len() || pad.pressed & START != 0 {
                leaving = Some(tick);
                audio.fade_ticks(layout.fade);
                audio.end_voices(layout.fade);
            }
        }
        let opacity = leaving.map_or_else(|| layout.fade.saturating_sub(tick), |start| tick - start);
        ui.begin();
        layout.draw(&art);
        if opacity > 0 {
            ui.overlay([0, 0, 0, (255 * opacity / layout.fade) as u8]);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if [85, 156, 245, 460, 560, 950, 1400].contains(&tick)
            && std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("prologue")
        {
            screenshot(ui, &format!("prologue-{tick}.ppm"))?;
        }
        ui.finish();
        if leaving.is_some() && opacity == layout.fade {
            checkpoint!("Prologue: {step} steps, {tick} ticks");
            return Ok(true);
        }
    }
}

pub(super) fn show(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<bool> {
    match film::opening(game, pad, ui, audio) {
        Ok(false) => return Ok(false),
        Ok(true) => (),
        Err(e) => {
            checkpoint!("Story movie skipped: {e:#}");
            audio.fade();
        }
    }
    pictures(game, pad, ui, audio)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut pad = Pad {
        script: Some(std::collections::VecDeque::from(vec![0; 8000])),
        ..Default::default()
    };
    ensure!(film::opening(game, &mut pad, ui, audio)?, "Story movie");
    let start = ui.frames;
    ensure!(pictures(game, &mut pad, ui, audio)?, "Story pictures");
    let layout = Layout::load()?;
    assert_eq!(
        ui.frames - start,
        u64::from(layout.fade * 2 + layout.steps.iter().map(|s| s.wait).sum::<u32>())
    );
    let mut buttons = std::collections::VecDeque::from(vec![0; 240]);
    buttons[18] = START;
    buttons[130] = START;
    pad.script = Some(buttons);
    let start = ui.frames;
    ensure!(
        show(game, &mut pad, ui, audio)? && ui.frames - start < 220,
        "Skip both parts"
    );
    Ok(())
}
