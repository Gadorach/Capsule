//! The battle has been saved. Let the player make room without rolling
//! another prize or consuming another victory.
use super::*;
use crate::campaign::RewardKind;

#[derive(Deserialize)]
struct Layout {
    title: Part,
    gear: f32,
    fade: u32,
    first: usize,
    after_garage: usize,
    kinds: std::collections::BTreeMap<String, Options>,
}
#[derive(Deserialize)]
struct Options {
    choices: [Row; 2],
}

fn ask(
    game: &Game,
    parts: bool,
    returned: bool,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Option<bool>> {
    let data: toml::Table = toml::from_str(include_str!(
        "../../../../../../../content/definitions/screens/full_stock.toml"
    ))?;
    let layout: Layout = data["values"].clone().try_into()?;
    let settings: Settings = toml::Value::Table(game.table("choice_menu")?.values.clone()).try_into()?;
    let file = screen::menu_scene(&game.library, "story04_mdl.arc", 7, |_| 1)?;
    ensure!(file.pieces.len() >= 8, "Full stock menu art");
    let motion = settings.panel.motion(&file);
    let art = Pieces::new(file, |piece| match piece {
        0 => motion.len(),
        4..=7 => 3,
        _ => 1,
    });
    let camera = opengl::perspective(settings.field_of_view.to_radians(), ASPECT, 1., 3000.);
    let kind = if parts { "parts" } else { "borgs" };
    let rows = &layout.kinds[kind].choices;
    let mut row = if returned {
        layout.after_garage
    } else {
        layout.first
    };
    let mut repeat = Repeat::default();
    let mut accepted = None;
    for age in 1u32.. {
        pad.read();
        let buttons = pad.pressed | repeat.read(pad);
        if buttons & QUIT != 0 {
            return Ok(None);
        }
        if accepted.is_none() && age > settings.rest {
            if buttons & CROSS != 0 {
                audio.sound(122);
                accepted = Some(age);
            } else if buttons & (UP | DOWN) != 0 {
                row = 1 - row;
                audio.sound(119);
            }
        }
        let beat = accepted.map_or(0, |tick| age - tick);
        ui.begin();
        ui.overlay([0, 0, 0, 255]);
        let frame = (age - 1).min(settings.panel.opening) as usize;
        art.draw(settings.panel.part.piece, frame, motion[frame], camera, false);
        art.draw(layout.title.piece, 0, layout.title.at(), camera, false);
        if age >= settings.appearing {
            let y = rows[row].cursor;
            let bar = &settings.bar;
            art.draw(bar.piece, 0, at(bar.place[0], y, bar.place[2]), camera, false);
            let gear = &settings.gear;
            let spin = Affine3A::from_rotation_z((gear.turn * age as f32).to_radians());
            art.draw(
                gear.part.piece,
                0,
                at(layout.gear, y, gear.part.place[2]) * spin,
                camera,
                false,
            );
            for (i, item) in rows.iter().enumerate() {
                let look = if i != row {
                    settings.looks.aside
                } else if beat / settings.blink % 2 == 1 {
                    settings.looks.lit
                } else {
                    settings.looks.chosen
                };
                art.draw(item.part.piece, look, item.part.at(), camera, false);
            }
        }
        if beat > settings.wait {
            let alpha = (beat - settings.wait) * 255 / layout.fade;
            ui.veil([0, 0, 0, alpha.min(255) as u8]);
        } else if age < layout.fade {
            ui.veil(Fade::Black(layout.fade).colour(age, false));
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("full_stock") && age == 25 {
            screenshot(ui, &format!("full-{kind}-{row}.ppm"))?;
        }
        ui.finish();
        if beat >= settings.wait + layout.fade {
            return Ok(Some(row == 1));
        }
    }
    unreachable!()
}

pub(in crate::app::menu::story) fn resolve(
    game: &Game,
    s: &mut Campaign,
    store: &mut Store,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<bool> {
    while let Some(item) = s.pending_reward() {
        if !rewards::show(game, std::slice::from_ref(item), pad, ui, audio)? {
            return Ok(false);
        }
        let parts = matches!(item.kind, RewardKind::Part(_));
        let mut returned = false;
        while !s.has_room() {
            match ask(game, parts, returned, pad, ui, audio)? {
                None => return Ok(false),
                Some(false) => break,
                Some(true) => {
                    if !garage::make_room(game, pad, ui, audio, s, parts)? {
                        return Ok(false);
                    }
                    audio.fade();
                    returned = true;
                }
            }
        }
        let mut next = s.clone();
        let combined = next.resolve_reward(game, next.has_room())?;
        store.write(game, &next)?;
        *s = next;
        if !rewards::show(game, &combined, pad, ui, audio)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    for parts in [false, true] {
        let mut session = Session::open(game)?;
        let s = &mut session.campaign;
        s.fill_for_reward(game, parts)?;
        session.store.write(game, s)?;
        let mut keys = vec![START, 0, START, 0, CROSS];
        keys.extend([0; 35]);
        // Open Force Edit, then return without changing anything. The
        // second question must select the garage option by default.
        keys.extend([0; 26]);
        keys.extend([DOWN, 0, CROSS]);
        keys.extend([0; 46]);
        if parts {
            keys.extend([0, CIRCLE]);
        }
        keys.extend([0, CIRCLE]);
        keys.extend([0; 26]);
        if !parts {
            keys.extend([UP, 0]);
        }
        keys.push(CROSS);
        keys.extend([0; 46]);
        if parts {
            // Revisit the crystals, explicitly confirm a discard, and
            // leave the editor. The waiting crystal occupies that slot.
            keys.extend([0, CROSS]);
            for selection in [&[CROSS][..], &[UP, CROSS]] {
                keys.extend([0; 10]);
                for &button in selection {
                    keys.extend([0, button]);
                }
                keys.extend([0; 8]);
            }
            keys.extend([0, CIRCLE, 0, CIRCLE]);
        }
        let mut pad = Pad {
            script: Some(keys.into()),
            ..Default::default()
        };
        ensure!(
            resolve(game, s, &mut session.store, &mut pad, ui, audio)?,
            "Full stock input ended early: parts={parts}"
        );
        ensure!(
            s.pending_reward().is_none() && s.records.borgs == 0,
            "Unresolved reward"
        );
        if parts {
            ensure!(
                s.records.parts == 1 && s.stock.crystals.len() == 1000,
                "Crystal replacement"
            );
        } else {
            ensure!(
                s.stock.units.len() == 2200 && s.stock.units.last().unwrap().borg.as_str() == "pl0000",
                "Lost a stored borg"
            );
        }
        checkpoint!("Full stock: parts={parts} resolved");
    }
    Ok(())
}
