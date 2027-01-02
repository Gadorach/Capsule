//! Menus drawn over the force desk and its inventory lists.
use super::*;

pub(super) enum Choice {
    Pick(usize),
    Back,
    Quit,
}

pub(super) struct Popup {
    panel: usize,
    labels: &'static [usize],
    first_y: f32,
    disabled: u32,
    chosen: usize,
    first: usize,
    warning: Option<String>,
    title: Option<usize>,
}

impl Popup {
    fn new(panel: usize, labels: &'static [usize], first_y: f32) -> Self {
        Self {
            panel,
            labels,
            first_y,
            disabled: 0,
            chosen: 0,
            first: 0,
            warning: None,
            title: None,
        }
    }
    fn disable(&mut self, line: usize, disabled: bool) {
        if disabled {
            self.disabled |= 1 << line;
        }
    }
    pub(super) fn force(game: &Game, stock: &Stock, id: Option<usize>) -> Self {
        let mut menu = Self::new(16, &[18, 19, 20, 21, 22, 23], 25.);
        menu.disable(
            2,
            stock.slots().is_empty() || stock.forces.iter().all(|f| !f.slots.is_empty()),
        );
        menu.disable(3, stock.slots().is_empty());
        menu.disable(4, id.is_none() || stock.stored.len() >= 2000);
        menu.disable(5, !id.is_some_and(|i| stock.can_discard(game, i)));
        menu
    }
    pub(super) fn sort(crystals: bool) -> Self {
        if crystals {
            Self::new(15, &[27, 28, 30, 31], 15.)
        } else {
            Self::new(172, &[26, 27, 28, 29, 30, 161, 31], 30.)
        }
    }
    pub(super) fn tribes(current: Option<usize>) -> Self {
        let mut menu = Self::new(
            17,
            &[
                56, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55,
            ],
            35.,
        );
        menu.chosen = current.map_or(0, |n| (n + 1).min(menu.labels.len() - 1));
        menu.keep_inside();
        menu
    }
    pub(super) fn stored(game: &Game, stock: &Stock, id: usize) -> Self {
        let mut menu = Self::new(13, &[24, 23], 5.);
        menu.disable(0, stock.box_ids.len() >= 200);
        menu.disable(1, !stock.can_discard(game, id));
        menu
    }
    pub(super) fn crystal() -> Self {
        Self::new(11, &[25], 0.)
    }
    pub(super) fn confirm(warning: String) -> Self {
        let mut menu = Self::new(14, &[169, 170], 0.);
        menu.chosen = 1;
        menu.warning = Some(warning);
        menu
    }
    pub(super) fn discard(crystal: bool, memberships: usize) -> Self {
        let mut menu = Self::new(14, &[169, 170], 0.);
        menu.chosen = 1;
        menu.title = Some(if crystal { 167 } else { 168 });
        menu.warning = (memberships > 0).then(|| format!("Affected forces: {memberships}"));
        menu
    }
    fn keep_inside(&mut self) {
        self.first = self.first.clamp(self.chosen.saturating_sub(7), self.chosen);
    }
    pub(super) fn draw(&self, art: &Pieces, ui: &mut Ui, age: u32, frame: usize) {
        ui.veil([3, 9, 27, (110 * frame.min(8) / 8) as u8]);
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 1000.);
        let at = |x, y, d| place(Vec3::new(x, y, -315.2f32 + d));
        art.draw(self.panel, frame.min(25), at(0., 0., 0.), camera, false);
        if frame <= 8 {
            return;
        }
        let y = self.first_y - 10. * (self.chosen - self.first) as f32;
        art.draw(148, 1, at(0., y, 0.1), camera, false);
        art.draw(
            151,
            0,
            at(-32., y, 0.2) * Affine3A::from_rotation_z(-1.40625f32.to_radians() * age as f32),
            camera,
            false,
        );
        let x = if self.panel == 17 { -24.3 } else { 7.5 };
        for (i, &label) in self.labels.iter().enumerate().skip(self.first).take(8) {
            let look = if self.disabled & (1 << i) != 0 { 2 } else { 0 };
            art.draw(
                label,
                look,
                at(x, self.first_y - 10. * (i - self.first) as f32, 0.2),
                camera,
                false,
            );
        }
        if self.labels.len() > 8 && age % 72 < 49 {
            if self.first > 0 {
                art.draw(147, 0, at(0., 35., 48.2), camera, false);
            }
            if self.first + 8 < self.labels.len() {
                art.draw(
                    147,
                    0,
                    at(0., -35., 48.2) * Affine3A::from_rotation_z(std::f32::consts::PI),
                    camera,
                    false,
                );
            }
        }
        if let Some(id) = self.title {
            art.draw(id, 0, at(7.5, 12., 0.2), camera, false);
        }
        if let Some(message) = &self.warning {
            ui.rounded([234., 146., 492., 44.], 15., [41, 39, 97, 250]);
            ui.centred(480., 153., 25., message, WHITE);
        }
        popup_hints(art, ui, true);
    }
    pub(super) fn pick(
        mut self,
        art: &Pieces,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        mut behind: impl FnMut(&mut Ui),
    ) -> Choice {
        let mut repeat = Repeat::default();
        let mut tick = 0u32;
        let mut answer = None;
        loop {
            tick = tick.wrapping_add(1);
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Choice::Quit;
            }
            let b = pad.pressed | repeat.read(pad);
            if tick > 10 && answer.is_none() {
                if b & (UP | DOWN) != 0 {
                    self.chosen = wrap(self.chosen, if b & UP != 0 { -1 } else { 1 }, self.labels.len());
                    self.keep_inside();
                    audio.sound(119);
                }
                if b & CIRCLE != 0 {
                    audio.sound(123);
                    answer = Some((tick, Choice::Back));
                } else if b & CROSS != 0 {
                    if self.disabled & (1 << self.chosen) != 0 {
                        audio.sound(125);
                    } else {
                        audio.sound(122);
                        answer = Some((tick, Choice::Pick(self.chosen)));
                    }
                }
            }
            let frame = if let Some((start, _)) = &answer {
                let elapsed = tick - *start;
                if elapsed >= 8 {
                    return answer.unwrap().1;
                }
                8 - elapsed
            } else {
                tick.min(25)
            };
            ui.begin();
            behind(ui);
            self.draw(art, ui, tick, frame as usize);
            ui.finish();
        }
    }
}

impl Desk {
    pub(super) fn warn_empty(
        &self,
        game: &Game,
        c: &Campaign,
        h: &Hand,
        pad: &mut Pad,
        ui: &mut Ui,
    ) -> Result<bool> {
        let lines = (0..2)
            .map(|i| {
                Ok(collection::letters(
                    game,
                    &self.font,
                    &collection::translation(game, "no_force", i)?,
                    39,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 1000.);
        let mut tick = 0usize;
        loop {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            if tick >= 10 && pad.pressed & (CIRCLE | CROSS) != 0 {
                return Ok(true);
            }
            tick = (tick + 1).min(25);
            ui.begin();
            self.draw(game, c, h, ui);
            ui.veil([3, 9, 27, (110 * tick.min(8) / 8) as u8]);
            self.deck
                .draw(12, tick, place(Vec3::new(0., 0., -315.2)), camera, false);
            if tick > 8 {
                for (i, line) in lines.iter().enumerate() {
                    line.draw(usize::MAX, [340., 244. + 32. * i as f32], 1., 22.);
                }
            }
            popup_hints(&self.deck, ui, false);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if tick == 24 && std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("garage") {
                screenshot(ui, "garage-empty.ppm")?;
            }
            ui.finish();
        }
    }
    pub(super) fn store(
        &self,
        game: &Game,
        c: &mut Campaign,
        h: &mut Hand,
        id: usize,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> bool {
        let count = c.stock.memberships(id);
        if count != 0 {
            let message = format!("Store this borg and remove it from {count} force(s)?");
            match Popup::confirm(message).pick(&self.deck, pad, ui, audio, |ui| self.draw(game, c, h, ui)) {
                Choice::Quit => return false,
                Choice::Pick(0) => (),
                _ => return true,
            }
        }
        if c.stock.store_assigned(id) {
            h.clamp(&c.stock);
            audio.sound(122);
        } else {
            audio.sound(125);
        }
        true
    }

    pub(super) fn manage(
        &self,
        game: &Game,
        c: &mut Campaign,
        h: &mut Hand,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        let item = h.item(&c.stock);
        let choose = |popup: Popup, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>| {
            popup.pick(&self.deck, pad, ui, audio, |ui| self.draw(game, c, h, ui))
        };
        match choose(Popup::force(game, &c.stock, item), pad, ui, audio) {
            Choice::Back => (),
            Choice::Quit => return Ok(false),
            Choice::Pick(0) => {
                self.fade(game, c, h, ui, true, 30)?;
                if !self.browse(game, c, h, lists::Page::Roster, pad, ui, audio)? {
                    return Ok(false);
                }
                self.fade(game, c, h, ui, false, 30)?;
            }
            Choice::Pick(1) => {
                Fade::Black(30).towards(ui, game, Some(Destination::Keyboard), |ui, _| {
                    self.draw(game, c, h, ui);
                    Ok(())
                })?;
                if keyboard::edit(
                    game,
                    &mut c.stock.forces[c.stock.active].name,
                    keyboard::Kind::Force,
                    pad,
                    ui,
                    audio,
                )?
                .is_none()
                {
                    return Ok(false);
                }
                self.fade(game, c, h, ui, false, 30)?;
            }
            Choice::Pick(2) => {
                c.stock.copy_force();
                h.slot = 0;
            }
            Choice::Pick(3) => {
                let message = format!(
                    "Disband Force {:02}? All borgs will stay in the box.",
                    c.stock.active + 1
                );
                match choose(Popup::confirm(message), pad, ui, audio) {
                    Choice::Quit => return Ok(false),
                    Choice::Pick(0) => c.stock.disband(),
                    _ => (),
                }
            }
            Choice::Pick(4) => {
                if let Some(id) = item {
                    return Ok(self.store(game, c, h, id, pad, ui, audio));
                }
            }
            Choice::Pick(5) => {
                if let Some(id) = item {
                    match choose(Popup::discard(false, c.stock.memberships(id)), pad, ui, audio) {
                        Choice::Quit => return Ok(false),
                        Choice::Pick(0) => {
                            c.stock.discard(game, id);
                        }
                        _ => (),
                    }
                }
            }
            Choice::Pick(_) => unreachable!(),
        }
        h.clamp(&c.stock);
        Ok(true)
    }
}

fn popup_hints(deck: &Pieces, ui: &mut Ui, cancel: bool) {
    let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 1200.);
    let wide = Affine3A::from_scale(Vec3::new(ASPECT * 0.75, 1., 1.));
    deck.draw(3, 0, wide * place(Vec3::new(-18., -67.5, -272.)), camera, false);
    if cancel {
        ui.prompt(364., 517., CIRCLE, "Cancel");
        ui.prompt(536., 517., CROSS, "Confirm");
    } else {
        ui.prompt(398., 517., CROSS, "Return to Force Edit");
    }
}
