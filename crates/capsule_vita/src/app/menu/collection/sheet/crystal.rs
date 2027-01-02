//! A crystal can be inspected without unlocking the finished borg's sheet.
use super::*;

struct Crystal {
    art: Pieces,
    parts: Vec<Part>,
    crystal: Pieces,
    scale: f32,
    colour: usize,
    part: usize,
    code: String,
    lines: Vec<Label>,
    count: usize,
    needed: usize,
    duplicates: usize,
}
impl Crystal {
    fn load(game: &Game, stock: &Stock, index: usize) -> Result<Self> {
        let entry = &stock.crystals[index];
        let (id, colour, part) = entry;
        let recipe = &game.table("borg_recipes")?.values[id.as_str()];
        let needed = recipe["parts"].as_integer().context("Crystal recipe")? as usize;
        let number = recipe["number"].as_integer().context("Crystal number")? as usize;
        ensure!(
            (2..=5).contains(&needed) && (1..=needed).contains(&(*part as usize)),
            "Bad crystal part"
        );
        let count = stock
            .crystals
            .iter()
            .filter(|(b, c, _)| b == id && c == colour)
            .map(|(_, _, p)| *p)
            .collect::<BTreeSet<_>>()
            .len();
        let duplicates = stock.crystals.iter().filter(|c| *c == entry).count();
        let colour = colour_index(colour)?;
        let code = format!(
            "DATA CRYSTAL    {}{number:03}{}",
            translation(game, "crystal_letters", colour)?,
            translation(game, "crystal_letters", 15 + *part as usize)?
        );
        let art = Pieces::new(screen::scene(&game.library, "d001_mdl.arc")?, |i| {
            usize::from(matches!(i, 0..=3 | 31 | 32))
        });
        let mut crystal = Pieces::prepare_crystal(&game.library, id.as_str(), colour)?;
        let radius = crystal.radius(colour);
        ensure!(radius > 0. && radius.is_finite(), "Missing crystal shell");
        crystal.upload();
        let messages = text_file(game, "sh_msg.mdt")?;
        let name = &game.index.entries[id].name;
        let mut words = Vec::new();
        let mut values = [needed.to_string(), name.clone()].into_iter();
        for row in 0..game.table("crystal_page")?.rows.len() {
            let mut line = translation(game, "crystal_page", row)?;
            if line.contains("%s")
                && let Some(value) = values.next()
            {
                line = line.replacen("%s", &value, 1);
            }
            if !line.is_empty() {
                words.push(line);
            }
        }
        if let Some(value) = values.next() {
            words.insert(1.min(words.len()), value);
        }
        let palette = game.library.palettes.values().next().context("Crystal palette")?;
        let spacing = game.library.letter_width;
        let lines = words
            .into_iter()
            .enumerate()
            .map(|(i, line)| {
                let tokens = messages.write(&line);
                let columns = width(&tokens, spacing);
                let px = 23f32.min(255. / columns.max(1.));
                Label {
                    words: Letters::new(&messages, palette, &tokens, spacing, 9),
                    px,
                    point: [730. - columns * px * 0.5, 187. + 49. * i as f32],
                }
            })
            .collect();
        Ok(Self {
            art,
            parts: parts(game, "borg_sheet")?,
            crystal,
            scale: 135. / radius,
            colour,
            part: *part as usize - 1,
            code,
            lines,
            count,
            needed,
            duplicates,
        })
    }
    fn draw(&self, ui: &mut Ui, tick: u32) {
        let camera = Sheet::ground(&self.art, &self.parts, tick, ui);
        let centre = at(-220., 0., -1000.) * Affine3A::from_scale(Vec3::splat(self.scale));
        self.crystal.draw(
            self.colour,
            self.part,
            centre * Affine3A::from_rotation_y(tick as f32 * 0.018),
            camera,
            true,
        );
        self.crystal.draw(6, 0, centre, camera, true);
        for part in &self.parts {
            let [x, y, z] = part.place;
            let place = match part.piece {
                3 => at(x, y, z) * size(ASPECT * 0.75, 1.),
                31 | 32 => {
                    at(x + 180., y * 0.94, z)
                        * size(1., 0.94)
                        * Affine3A::from_rotation_z(if part.piece == 32 {
                            (part.rank as f32 * 22.5 - tick as f32 * 1.40625).to_radians()
                        } else {
                            0.
                        })
                }
                _ => continue,
            };
            self.art.draw(part.piece, 0, place, camera, false);
        }
        ui.centred(480., 40., 29., &self.code, WHITE);
        for line in &self.lines {
            line.draw();
        }
        ui.centred(
            730.,
            396.,
            27.,
            &format!("{} / {} parts", self.count, self.needed),
            [30, 57, 68, 255],
        );
        ui.rect([0., 497., 960., 47.], DARK);
        ui.centred(
            480.,
            505.,
            25.,
            &format!(
                "Part {}     In storage: {}          Circle   Back",
                self.part + 1,
                self.duplicates
            ),
            WHITE,
        );
    }
}

pub(in crate::app::menu) fn inspect_crystal(
    game: &Game,
    stock: &Stock,
    index: usize,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<bool> {
    let crystal = Crystal::load(game, stock, index)?;
    Fade::Black(16).enter(ui, |ui, step| {
        crystal.draw(ui, step);
        Ok(())
    })?;
    let mut tick = 17u32;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if pad.pressed & CIRCLE != 0 {
            audio.sound(123);
            Fade::Black(16).leave(ui, |ui, step| {
                crystal.draw(ui, tick + step);
                Ok(())
            })?;
            return Ok(true);
        }
        ui.begin();
        crystal.draw(ui, tick);
        ui.finish();
        tick = tick.wrapping_add(1);
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, stock: &mut Stock, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    for (i, id) in ["pl0006", "pl0007", "pl000a", "pl0504"].into_iter().enumerate() {
        stock.crystals.push((id.parse()?, "normal".into(), 2));
        let crystal = Crystal::load(game, stock, i)?;
        ui.begin();
        crystal.draw(ui, 22);
        screenshot(ui, &format!("sheet-crystal-{i}.ppm"))?;
        ui.finish();
    }
    let mut pad = Pad {
        script: Some([0, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(
        inspect_crystal(game, stock, 0, &mut pad, ui, audio)?,
        "Crystal return"
    );
    Ok(())
}
