//! One player owns the campaign, inventory, forces and unlocked stages.
use super::*;

impl Menu {
    // Some(true) selected, Some(false) cancelled, None closed the application.
    pub(in crate::app::menu) fn select_player(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Option<bool> {
        self.select_for(game, pad, ui, audio, self.page.and_then(Page::destination))
    }
    pub(in crate::app::menu) fn select_for(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        destination: Option<Destination>,
    ) -> Option<bool> {
        match self.pick_file(game, pad, ui, audio, destination) {
            Ok(reply) => reply,
            Err(error) => {
                report(&error, pad, ui);
                Some(false)
            }
        }
    }
    fn pick_file(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        destination: Option<Destination>,
    ) -> Result<Option<bool>> {
        let mut files = (0..Store::PLAYERS)
            .map(|slot| Store::player(game, slot))
            .collect::<Vec<_>>();
        if let Some(current) = &self.story
            && current.store.has_save()
            && crate::campaign::save_root().is_none()
        {
            files[self.player] = Ok((current.store.clone(), Some(current.campaign.clone())));
        }
        let mut row = self.player;
        let mut labels = Vec::new();
        if files
            .iter()
            .any(|file| matches!(file, Ok((_,Some(s))) if !s.name.is_ascii()))
        {
            let font = collection::text_file(game, "msg00.mdt")?;
            for (index, file) in files.iter().enumerate() {
                if let Ok((_, Some(s))) = file
                    && !s.name.is_ascii()
                {
                    labels.push((index, collection::letters(game, &font, &s.name, 5)));
                }
            }
        }
        let mut repeat = Repeat::default();
        let mut arrival = Some(
            if matches!(self.page, Some(Page::Versus | Page::Challenge | Page::Replay)) {
                Fade::Black(32)
            } else {
                Fade::Light(32)
            },
        );
        loop {
            let draw = |ui: &mut Ui, _: u32| -> Result<()> {
                ui.overlay([9, 24, 48, 255]);
                ui.centred(480., 26., 46., "PLAYER FILES", GOLD);
                for (index, file) in files.iter().enumerate() {
                    let y = 100. + 88. * index as f32;
                    let chosen = row == index;
                    ui.rect(
                        [122., y, 716., 77.],
                        if chosen {
                            [191, 77, 12, 255]
                        } else {
                            [23, 58, 94, 255]
                        },
                    );
                    ui.text(150., y + 15., 38., &format!("{:02}", index + 1), GOLD);
                    match file {
                        Ok((_, Some(s))) => {
                            if s.name.is_ascii() {
                                ui.text(225., y + 6., 32., &s.name, WHITE);
                            }
                            let status = if s.over {
                                "Cleared"
                            } else if s.begun {
                                "Story"
                            } else {
                                "New story"
                            };
                            ui.text(
                                225.,
                                y + 43.,
                                22.,
                                &format!(
                                    "{status}    {} battles     {} GF     {} borgs",
                                    s.battles,
                                    s.energy,
                                    s.stock.units.len()
                                ),
                                WHITE,
                            );
                            ui.centred(
                                738.,
                                y + 21.,
                                28.,
                                &format!("Force {:02}", s.stock.active + 1),
                                WHITE,
                            );
                        }
                        Ok((_, None)) => ui.text(225., y + 19., 30., "Create player", WHITE),
                        Err(_) => ui.text(
                            225.,
                            y + 19.,
                            25.,
                            "Cannot read this file. Original preserved.",
                            WHITE,
                        ),
                    }
                }
                ui.centred(
                    480.,
                    481.,
                    26.,
                    "Cross   Choose       Triangle   Rename       Circle   Back",
                    BLUE,
                );
                if self.page == Some(Page::Story) {
                    ui.centred(480., 514., 21., "Select   Mission Test without saving", WHITE);
                }
                if !labels.is_empty() {
                    ui.overlay([0; 4]);
                    for (index, name) in &labels {
                        name.draw(usize::MAX, [225., 106. + *index as f32 * 88.], 1.2, 24.);
                    }
                }
                Ok(())
            };
            if let Some(fade) = arrival.take() {
                fade.enter(ui, draw)?;
            }
            ui.begin();
            draw(ui, 0)?;
            capture(ui, "player-files", true)?;
            ui.finish();
            pad.read();
            let b = pad.pressed | repeat.read(pad);
            if b & QUIT != 0 {
                return Ok(None);
            }
            if b & CIRCLE != 0 {
                Fade::Black(32).leave(ui, draw)?;
                return Ok(Some(false));
            }
            if b & SELECT != 0 && self.page == Some(Page::Story) {
                Fade::Black(32).leave(ui, draw)?;
                self.page = Some(Page::Replay);
                return Ok(Some(true));
            }
            if b & (UP | DOWN) != 0 {
                row = wrap(row, if b & DOWN != 0 { 1 } else { -1 }, files.len());
                audio.sound(119);
                continue;
            }
            if b & (CROSS | TRIANGLE) == 0 {
                continue;
            }
            let Ok((_, saved)) = &files[row] else {
                audio.sound(125);
                continue;
            };
            let next = if matches!(self.page, Some(Page::Story | Page::Collection)) {
                Fade::Light(32)
            } else {
                Fade::Black(32)
            };
            if saved.is_none() || b & TRIANGLE != 0 {
                if b & TRIANGLE != 0 && saved.is_none() {
                    audio.sound(125);
                    continue;
                }
                let mut draft = match saved.as_ref() {
                    Some(player) => player.clone(),
                    None => Campaign::new(game, micros() as u32)?,
                };
                Fade::Black(32).towards(ui, game, Some(Destination::Keyboard), draw)?;
                match keyboard::edit_to(
                    game,
                    &mut draft.name,
                    keyboard::Kind::Player,
                    pad,
                    ui,
                    audio,
                    next,
                )? {
                    None => return Ok(None),
                    Some(false) => {
                        arrival = Some(Fade::Black(32));
                        continue;
                    }
                    Some(true) => (),
                }
                let Ok((store, saved)) = &mut files[row] else {
                    unreachable!()
                };
                store.write(game, &draft)?;
                *saved = Some(draft);
            } else {
                next.towards(ui, game, destination, draw)?;
            }
            let (store, saved) = files.swap_remove(row)?;
            self.story = Some(Session {
                store,
                campaign: saved.context("Missing player")?,
                battle: None,
                resume: false,
                after: None,
            });
            self.player = row;
            self.quick_force = None;
            self.force_battle = None;
            audio.sound(122);
            return Ok(Some(true));
        }
    }
}
