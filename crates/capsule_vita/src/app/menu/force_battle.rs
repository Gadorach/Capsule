//! Saved-force Versus. Choices belong to this match, never to Story.
use super::*;
#[cfg(all(feature = "preview", not(target_os = "vita")))]
use crate::campaign::Campaign;
use crate::game::versus::{Setup, TIMES};
use crate::render::screen::{Pieces, selected_scene};

// Only the stage pieces of the original Versus room are used. Keep them
// with the preview so the GPU allocations are gone before deployment.
pub(super) struct StagePanel {
    pieces: Option<Pieces>,
}

impl StagePanel {
    pub(super) fn load(game: &Game, setup: &Setup) -> Result<Pieces> {
        crate::game::check_memory()?;
        let mut stages: std::collections::BTreeSet<_> = setup.stages.iter().map(|s| s.number).collect();
        stages.insert(setup.random_stage);
        let selected = stages.iter().map(|n| 112 + n).chain([94, 95, 96]).collect();
        let room = selected_scene(&game.library, "vsel00_mdl.arc", &selected)?;
        let count = stages.last().copied().context("Versus stage pictures")? + 1;
        ensure!(room.pieces.len() >= 112 + count, "Incomplete Versus room");
        checkpoint!(
            "Versus room: {} bytes, {} stage pictures",
            room.model.byte_count(),
            stages.len()
        );
        // See versus_panel.toml [stage] and stage_shows in the desktop scripts.
        let frames = |id| match id {
            94 | 95 => 1,
            96 => count,
            112.. => usize::from(stages.contains(&(id - 112))),
            _ => 0,
        };
        Ok(Pieces::new(room, frames))
    }

    fn draw(&self, setup: &Setup, ui: &mut Ui) {
        let number = setup.stage.map_or(setup.random_stage, |i| setup.stages[i].number);
        if let Some(art) = &self.pieces {
            let camera = Mat4::from_translation(Vec3::new(-0.59, 0.12, 0.))
                * Mat4::from_scale(Vec3::new(0.74, 0.74, 1.))
                * opengl::perspective(41f32.to_radians(), ASPECT, 1., 2000.);
            let place = |y, z, angle: f32| {
                Affine3A::from_translation(Vec3::new(0., y, z))
                    * Affine3A::from_rotation_x(angle.to_radians())
            };
            art.draw(94, 0, place(0., -485.6, 45.), camera, false);
            art.draw(112 + number, 0, place(0., -485.6, 45.), camera, false);
            art.draw(95, 0, place(20.3997, -471.664, -45.), camera, false);
            art.draw(96, number, place(19.3476, -471.663, -45.), camera, false);
        }
        let title = setup.stage.map_or_else(
            || "Random stage".into(),
            |i| format!("Stage   {} / {}", i + 1, setup.stages.len()),
        );
        ui.centred(205., 400., 29., &title, GOLD);
        ui.centred(205., 436., 22., "Unlocked in Story", WHITE);
    }
}

pub(in crate::app) struct Battle {
    pub(in crate::app) setup: Setup,
    pub(in crate::app) seats: Option<crate::game::versus::Seats>,
    pub(super) guest: Option<Box<story::Session>>,
    pub(super) player_name: Option<String>,
    row: usize,
    members: [usize; 2],
}

impl Menu {
    pub(super) fn open_force_battle(&mut self, game: &Game) -> Result<()> {
        if self.story.is_none() {
            self.story = Some(story::Session::open(game)?);
        }
        let file = self.story.as_ref().unwrap().campaign.versus_file(game)?;
        self.force_battle = Some(Battle {
            setup: Setup::new(game, file)?,
            seats: None,
            guest: None,
            player_name: None,
            row: 0,
            members: [0; 2],
        });
        Ok(())
    }
}

pub(super) fn next(current: Option<usize>, count: usize, step: i32) -> Option<usize> {
    wrap(current.map_or(0, |i| i + 1), step, count + 1).checked_sub(1)
}

// Each additional speed from the desktop rules is added to the earlier
// steps as the same direction stays down.
pub(super) fn amount(held: u32) -> i32 {
    [10, 100, 1000, 10000, 100000]
        .into_iter()
        .take(1 + held as usize / 60)
        .sum()
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise(game: &Game, campaign: &mut Campaign, pad: &mut Pad) -> Result<()> {
    let stock = &mut campaign.stock;
    stock.forces[0].slots = vec![0, 1, 2];
    let mut copy = stock.units[1].clone();
    copy.colour = "gold".into();
    copy.level = 2;
    copy.cost = game.index.borg(&copy.borg)?.energy_cost["gold"];
    stock.units.push(copy);
    stock.box_ids.insert(0, 3);
    stock.forces[19].name = "Gold Team".into();
    stock.forces[19].slots = vec![1, 3, 2];
    let mut script = std::collections::VecDeque::from([0, SQUARE, 0, CIRCLE, 0, SQUARE]);
    script.extend([0; 90]);
    script.extend([DOWN, 0]);
    script.extend([LEFT; 140]);
    script.extend([0, CROSS, 0]);
    script.extend([RIGHT; 140]);
    script.extend([0, DOWN, 0, LEFT, 0, R]);
    script.extend([0; 120]);
    script.extend([DOWN, 0, LEFT, 0, DOWN, 0, RIGHT]);
    script.extend([0; 24]);
    script.extend([DOWN, 0, RIGHT, 0, DOWN, 0, RIGHT]);
    script.extend([0; 80]);
    script.push_back(CROSS);
    pad.script = Some(script);
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
impl Battle {
    pub(super) fn check_choices(&self, story: &Campaign, pad: &Pad) -> Result<()> {
        let setup = &self.setup;
        ensure!(
            pad.script.as_ref().is_some_and(|s| s.is_empty()),
            "Unaffordable force started"
        );
        ensure!(
            story.stock.active == 0 && story.stock.forces[19].slots == [1, 3, 2],
            "Story lineup changed"
        );
        ensure!(
            setup.selected == [Some(0), Some(1)] && self.members == [0, 1],
            "Force selection"
        );
        ensure!(
            setup.stage == Some(0) && setup.time == 1 && setup.skill == 5,
            "Versus rule changes"
        );
        ensure!(
            setup.paid(0).len() == 3 && setup.paid(1).len() == 3,
            "Expected full forces"
        );
        checkpoint!("Force Battle: two saved forces, member preview, stage and time selected");
        Ok(())
    }
    pub(super) fn capture(&self, preview: &Preview, ui: &Ui, pad: &Pad) -> Result<()> {
        let Some(remaining) = pad.script.as_ref().map(|s| s.len()) else {
            return Ok(());
        };
        let name = match (self.row, remaining) {
            (4, _) if self.setup.stage == Some(0) && pad.script.as_ref().unwrap().front() == Some(&DOWN) => {
                ensure!(
                    preview.stage_panel.as_ref().is_some_and(|p| p.pieces.is_some()),
                    "Missing stage art"
                );
                return screenshot(ui, "force-battle-stage.ppm");
            }
            (0, _) if preview.age == 65 => "force-battle-open",
            (1, _) if !self.ready() && pad.script.as_ref().unwrap().front() == Some(&CROSS) => {
                "force-battle-limit"
            }
            (2, _) if preview.age == 80 => "force-battle-gold",
            (6, 1) => "force-battle-ready",
            _ => return Ok(()),
        };
        ensure!(preview.ready() && !preview.failed, "Missing preview at {name}");
        screenshot(ui, &format!("{name}.ppm"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_content::asset::AssetReference;
    use capsule_model::scene::SceneFile;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn versus_panel_keeps_the_disc_surfaces_and_regional_name_tracks() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let asset = AssetReference::whole("vsel00_mdl.arc".to_owned().try_into()?);
        let whole = game.library.model::<SceneFile>(&asset)?;
        let mut keep = std::collections::BTreeSet::from([94, 95, 96]);
        let stages = &game.table("versus_stages")?.rows;
        for row in stages {
            keep.insert(112 + row["stage"].as_integer().context("stage")? as usize);
        }
        let part = selected_scene(&game.library, "vsel00_mdl.arc", &keep)?;
        eprintln!(
            "Versus room: {} bytes complete, {} for all stages",
            whole.model.byte_count(),
            part.model.byte_count()
        );
        assert!(part.model.byte_count() < whole.model.byte_count() / 2);
        assert_eq!(part.model.skeleton, whole.model.skeleton);
        assert_eq!(part.pieces.len(), whole.pieces.len());
        assert!(part.model.meshes.iter().all(|m| keep.contains(&m.part)));
        for id in keep {
            let source = &whole.pieces[id];
            let picked = &part.pieces[id];
            assert_eq!(source.first_joint, picked.first_joint);
            assert_eq!(source.skeleton, picked.skeleton);
            let meshes = whole
                .model
                .meshes
                .iter()
                .filter(|mesh| mesh.part == id)
                .collect::<Vec<_>>();
            let retained = part
                .model
                .meshes
                .iter()
                .filter(|mesh| mesh.part == id)
                .collect::<Vec<_>>();
            assert_eq!(meshes.len(), retained.len());
            assert!(!meshes.is_empty());
            for (a, b) in meshes.into_iter().zip(retained) {
                assert_eq!(a.vertices, b.vertices);
                assert_eq!(a.indices, b.indices);
                for frame in 0..if id == 96 { stages.len() } else { 1 } {
                    let sample = |file: &SceneFile, material: usize| {
                        let base = &file.model.materials[material];
                        file.pieces[id]
                            .animations
                            .first()
                            .and_then(|a| a.material(material))
                            .map_or_else(|| base.clone(), |a| a.sample(frame as f32, base))
                    };
                    let left = sample(&whole, a.material);
                    let right = sample(&part, b.material);
                    assert_eq!(left.layers.len(), right.layers.len());
                    for (l, r) in left.layers.iter().zip(&right.layers) {
                        assert!(
                            whole.model.textures[l.texture] == part.model.textures[r.texture],
                            "piece {id} look {frame}"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn force_navigation_passes_random_and_accelerates_with_the_desktop_rules() {
        assert_eq!(next(Some(0), 2, -1), None);
        assert_eq!(next(None, 2, -1), Some(1));
        assert_eq!(next(Some(1), 2, 1), None);
        assert_eq!(
            [0, 59, 60, 120, 180, 240, 4096].map(amount),
            [10, 10, 110, 1110, 11110, 111110, 111110]
        );
    }
}

impl Battle {
    pub(super) fn seated(
        mut setup: Setup,
        seats: crate::game::versus::Seats,
        guest: Option<Box<story::Session>>,
        player_name: String,
    ) -> Self {
        setup.selected[0] = seats.forces[seats.player];
        Self {
            setup,
            seats: Some(seats),
            guest,
            player_name: Some(player_name),
            row: 0,
            members: [0; 2],
        }
    }

    pub(super) fn refresh(
        &mut self,
        game: &Game,
        campaign: &crate::campaign::Campaign,
        next: Next,
    ) -> Result<()> {
        let old = &self.setup;
        let mut fresh = Setup::new(game, campaign.versus_file(game)?)?;
        for side in 0..2 {
            let selected = match (side, next) {
                (0, Next::Fight(selected)) => selected,
                _ => old.force(side).map(|f| f.number - 1),
            };
            fresh.selected[side] = selected.and_then(|n| fresh.forces.iter().position(|f| f.number == n + 1));
            self.members[side] = fresh
                .force(side)
                .map_or(0, |f| self.members[side].min(f.units.len() - 1));
        }
        fresh.stage = old.stage.and_then(|index| {
            fresh
                .stages
                .iter()
                .position(|s| s.number == old.stages[index].number)
        });
        fresh.skill = old.skill;
        fresh.time = old.time;
        fresh.energy = old.energy;
        self.setup = fresh;
        Ok(())
    }

    pub(super) fn ready(&self) -> bool {
        self.setup.ready(0) && self.setup.ready(1)
    }

    pub(in crate::app) fn name(&self) -> &str {
        self.player_name
            .as_deref()
            .unwrap_or_else(|| self.setup.force(0).map_or("Random", |force| &force.name))
    }

    pub(super) fn change(&mut self, b: u32, held: u32, audio: &mut Audio<'_>) {
        let vertical = i32::from(b & DOWN != 0) - i32::from(b & UP != 0);
        let step = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0);
        let member = i32::from(b & R != 0) - i32::from(b & L != 0);
        let setup = &mut self.setup;
        if vertical != 0 {
            self.row = wrap(self.row, vertical, 7);
        } else if step != 0 {
            let side = self.row / 2;
            match self.row {
                0 | 2 => {
                    setup.selected[side] = next(setup.selected[side], setup.forces.len(), step);
                    self.members[side] = 0;
                }
                1 | 3 => {
                    let before = setup.energy[side];
                    let after = before
                        .saturating_add_signed(step * amount(held))
                        .clamp(setup.limits[0], setup.limits[1]);
                    if before == after {
                        return;
                    }
                    setup.energy[side] = after;
                }
                4 => setup.stage = next(setup.stage, setup.stages.len(), step),
                5 => setup.time = (setup.time as i32 + step).clamp(0, TIMES.len() as i32 - 1) as usize,
                _ => setup.skill = wrap(setup.skill as usize, step, 16) as u32,
            }
        } else if member != 0 && !matches!(self.row, 4 | 5) {
            let side = (self.row / 2).min(1);
            let Some(force) = setup.force(side) else { return };
            self.members[side] = wrap(self.members[side], member, force.units.len());
        } else {
            return;
        }
        audio.sound(119);
    }

    pub(super) fn draw(&self, game: &Game, preview: &mut Preview, ui: &mut Ui) -> Result<()> {
        let setup = &self.setup;
        ui.overlay([5, 12, 30, 185]);
        let side = (self.row / 2).min(1);
        if matches!(self.row, 4 | 5) {
            if preview.index.is_some() {
                preview.hide();
            }
            let panel = preview.stage_panel.get_or_insert_with(|| StagePanel {
                pieces: StagePanel::load(game, setup)
                    .inspect_err(|e| checkpoint!("Versus pictures unavailable: {e:#}"))
                    .ok(),
            });
            panel.draw(setup, ui);
        } else if let Some(force) = setup.force(side) {
            let slot = self.members[side];
            let unit = &setup.owned[force.units[slot]];
            let colour = crate::campaign::COLOURS
                .into_iter()
                .find(|&name| name == unit.colour);
            if let Some(index) = game.roster.iter().position(|id| id == &unit.borg) {
                preview.show_copy(PreviewKey { index, colour }, unit.level as i32, ui)?;
            } else if preview.index.is_some() {
                preview.hide();
            }
            let name = &game.index.entries[&unit.borg].name;
            if name.is_ascii() {
                ui.centred(205., 37., 32., name, WHITE);
            }
            let paid = slot < setup.paid(side).len();
            ui.centred(
                205.,
                403.,
                25.,
                &format!(
                    "{}    Lv. {}    {} / {}",
                    unit.colour,
                    unit.level + 1,
                    slot + 1,
                    force.units.len()
                ),
                GOLD,
            );
            ui.centred(
                205.,
                437.,
                23.,
                if paid { "Deploying" } else { "Outside GF limit" },
                if paid { BLUE } else { GOLD },
            );
        } else {
            if preview.index.is_some() {
                preview.hide();
            }
            ui.centred(205., 158., 80., "?", GOLD);
            ui.centred(205., 262., 30., "Random force", WHITE);
            ui.centred(205., 306., 22., "Drawn from your box", BLUE);
        }
        let x = 388.;
        ui.rect([x, 20., 552., 450.], DARK);
        ui.centred(x + 276., 28., 42., "FORCE BATTLE", GOLD);
        let stage = setup.stage.map_or_else(
            || "Random".into(),
            |index| {
                let id = &setup.stages[index].id;
                game.library.stages[id]
                    .name
                    .in_languages(["en"])
                    .filter(|n| n.is_ascii())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Stage {:02}", index + 1))
            },
        );
        let force = |side| {
            setup.force(side).map_or_else(
                || "Random".into(),
                |lineup| {
                    let name = if lineup.name.is_empty() || !lineup.name.is_ascii() {
                        "Force"
                    } else {
                        &lineup.name
                    };
                    format!("{:02}   {}", lineup.number, name)
                },
            )
        };
        let energy = |side| {
            let limit = setup.energy[side];
            setup.force(side).map_or_else(
                || format!("{limit} GF"),
                |lineup| {
                    format!(
                        "{limit} GF     {} / {} ready",
                        setup.paid(side).len(),
                        lineup.units.len()
                    )
                },
            )
        };
        let time = TIMES[setup.time];
        let rows = [
            ("1P force", force(0)),
            ("1P limit", energy(0)),
            ("CPU force", force(1)),
            ("CPU limit", energy(1)),
            ("Stage", stage),
            (
                "Time",
                if time == 0 {
                    "Unlimited".into()
                } else {
                    format!("{} min", time / 60)
                },
            ),
            ("CPU skill", setup.skill.to_string()),
        ];
        for (row, (label, value)) in rows.iter().enumerate() {
            let y = 85. + row as f32 * 46.;
            let selected = self.row == row;
            let tint = match row {
                0 | 1 => [19, 91, 67, 245],
                2 | 3 => [122, 40, 54, 245],
                _ => [27, 61, 99, 245],
            };
            ui.rect(
                [x + 13., y, 526., 42.],
                if selected { [218, 87, 18, 255] } else { tint },
            );
            ui.text(x + 29., y + 6., 26., label, WHITE);
            if selected {
                ui.text(x + 166., y + 6., 26., "<", GOLD);
                ui.text(x + 510., y + 6., 26., ">", GOLD);
            }
            let size = (560. / value.len().max(1) as f32).clamp(16., 27.);
            ui.centred(x + 346., y + (40. - size) / 2., size, value, WHITE);
        }
        let tip = if !setup.ready(0) {
            "1P needs more GF for the first borg"
        } else if !setup.ready(1) {
            "CPU needs more GF for the first borg"
        } else if matches!(self.row, 1 | 3) && setup.limits[0] == setup.limits[1] {
            "GF fixed by the saved forces"
        } else {
            "CPU pays two thirds of each borg's GF"
        };
        ui.centred(x + 276., 421., 23., tip, if self.ready() { BLUE } else { GOLD });
        ui.rect([0., 480., 960., 64.], DARK);
        ui.centred(
            480.,
            495.,
            26.,
            "D-pad   Choose      L / R   Members      Cross   Choose force      Circle   Back",
            WHITE,
        );
        Ok(())
    }
}
