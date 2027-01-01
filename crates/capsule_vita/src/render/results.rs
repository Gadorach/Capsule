//! Single-player results, in the coordinates of battle_results.toml.
use super::{
    Affine3A, GOLD, Mat4, Ui, Vec3, opengl,
    screen::{ASPECT, Pieces, scene},
};
use anyhow::{Context, Result};
use capsule_content::definition::campaign::MissionDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{BattleOutcome, UnitTally};
use glam::Quat;

fn points(lib: &ContentLibrary, table: &str, energy: i64) -> Result<i64> {
    let rows = &lib
        .free_tables
        .get(&table.parse()?)
        .context("Missing score table")?
        .rows;
    let mut value = 0;
    for row in rows {
        if energy
            < row
                .get("from")
                .and_then(toml::Value::as_integer)
                .context("Score threshold")?
        {
            break;
        }
        value = row
            .get("points")
            .and_then(toml::Value::as_integer)
            .context("Score points")?;
    }
    Ok(value)
}

fn percent(count: u32, total: u64) -> i64 {
    if total == 0 {
        0
    } else {
        (100. * count as f32 / total as f32 * 100.) as i64
    }
}

struct Row {
    label: usize,
    amount: Option<i64>,
    unit: Option<usize>,
    score: Option<i64>,
}

pub struct Results {
    pieces: Pieces,
    rows: Vec<Row>,
    outcome: BattleOutcome,
    portraits: Option<Portraits>,
}

struct Portraits {
    leader: Pieces,
    rest: u32,
    length: u32,
    rivals: Vec<Pieces>,
    answer: Option<u32>,
}

impl Portraits {
    fn new(
        lib: &ContentLibrary,
        mission: &MissionDefinition,
        won: bool,
        partner: Option<usize>,
    ) -> Result<Self> {
        // The ally's result archive contains both characters. Mission Test
        // has no campaign partner, so it uses the disc's initial choice.
        let field = |key: &str| {
            mission
                .values
                .get(key)
                .and_then(toml::Value::as_integer)
                .unwrap_or(0)
        };
        let ally = partner
            .map(|n| n as i64)
            .unwrap_or_else(|| match (field("sides"), field("ally")) {
                (3, 0) => 1,
                (_, id @ 1..=13) => id,
                _ => 0,
            });
        let expression = if won { 3 } else { 4 };
        let mut file = scene(lib, &format!("face{ally:02x}{expression:02}_mdl.arc"))?;
        let length = file
            .pieces
            .first()
            .and_then(|p| p.animations.first())
            .map_or(0, |a| a.length as u32)
            .min(120);
        // The separate black shadow quads are listed after their foreground.
        // The flat HUD has no depth buffer; draw the farthest quads first.
        file.model.meshes.sort_by(|a, b| {
            let z = |m: &capsule_model::mesh::Mesh| m.vertices.first().map_or(0., |v| v.position.z);
            z(a).total_cmp(&z(b))
        });
        let leader = Pieces::new(file, |id| if id == 0 { length as usize + 1 } else { 0 });
        let mut rivals = Vec::new();
        for id in mission
            .battle
            .teams
            .iter()
            .skip(1)
            .flat_map(|team| &team.commanders)
            .filter_map(|c| {
                c.commander
                    .as_ref()?
                    .as_str()
                    .strip_prefix("commander_")?
                    .parse::<u8>()
                    .ok()
            })
            .filter(|n| (1..=13).contains(n))
            .take(2)
        {
            let expression = if won { 5 } else { 0 };
            let file = scene(lib, &format!("face{id:02x}{expression:02}_mdl.arc"))?;
            rivals.push(Pieces::new(file, |_| 1));
        }
        Ok(Self {
            leader,
            rest: if won { 53 } else { 34 },
            length,
            rivals,
            answer: None,
        })
    }

    fn draw(&self, tick: u32, leave: u32, projection: Mat4) {
        let edge = (ASPECT - 4. / 3.) * 0.2679492;
        let frame = (tick.min(self.rest) + leave).min(self.length);
        if leave == 0 || frame < self.length {
            self.leader.draw(
                0,
                frame as usize,
                Affine3A::from_translation(Vec3::new(-637. * edge, 0., 0.)),
                projection,
                false,
            );
        }
        if let Some(start) = self.answer {
            let age = tick.saturating_sub(start) as f32;
            let offset = 190. - age.min(12.) * 19. + (age - 12.).clamp(0., 4.) * 9.5 + leave as f32 * 19.;
            for (picture, (x, y, z, size)) in self
                .rivals
                .iter()
                .zip([(135.6654, -106.886, -512., 0.6), (74.508, -142.3, -638., 0.715)])
            {
                let place = Affine3A::from_translation(Vec3::new(x - z * edge + offset, y, z))
                    * Affine3A::from_scale(Vec3::new(size, size, 1.));
                picture.draw(0, 0, place, projection, false);
            }
        }
    }
}

impl Results {
    pub fn new(
        lib: &ContentLibrary,
        t: UnitTally,
        outcome: BattleOutcome,
        story: Option<&MissionDefinition>,
        partner: Option<usize>,
    ) -> Result<Self> {
        let gained = t.energy_destroyed as i64;
        let lost = t.energy_lost as i64;
        let gains = points(lib, "score_gains", gained)?;
        let costs = points(lib, "score_losses", lost)?;
        let bonus = if t.has_struck_first { 5000 } else { 0 };
        let hit_rate = percent(t.hits, t.attacks.into());
        let dodges = percent(
            t.threats.saturating_sub(t.struck),
            u64::from(t.threats) + u64::from(t.struck_by_chance),
        );
        let mut rows = Vec::new();
        for (label, amount, unit, score) in [
            (3, Some(i64::from(t.attacks)), Some(24), None),
            (4, Some(hit_rate), Some(26), None),
            (6, Some(dodges), Some(26), None),
            (7, Some(i64::from(t.defeats)), Some(25), None),
            (8, Some(gained), None, Some(gains)),
            (9, Some(i64::from(t.losses)), Some(25), None),
            (10, Some(lost), None, Some(costs)),
            (14, Some(i64::from(t.ally_losses)), Some(25), None),
            (13, None, None, Some(bonus)),
            (20, None, None, Some(gains + costs + bonus)),
        ] {
            if label != 13 || bonus != 0 {
                rows.push(Row {
                    label,
                    amount,
                    unit,
                    score,
                });
            }
        }
        checkpoint!(
            "Results {outcome:?}: attacks={} hits={} defeats={} losses={} points={}",
            t.attacks,
            t.hits,
            t.defeats,
            t.losses,
            gains + costs + bonus
        );
        let mut board = scene(lib, "rpot00_mdl.arc")?;
        // The back of the plate is orange. Only the blue face is visible
        // from the first player's side of the single-view board.
        board
            .pieces
            .get_mut(1)
            .context("Result plate")?
            .hidden_joints
            .push(2);
        let pieces = Pieces::new(board, |i| match i {
            30 => 20,
            1 | 3 | 4 | 6..=10 | 13 | 14 | 20 | 24..=26 | 28 | 29 | 35 | 36 | 54 | 55 | 58..=61 | 70 => 1,
            _ => 0,
        });
        Ok(Self {
            pieces,
            rows,
            outcome,
            portraits: story.and_then(|m| {
                Portraits::new(lib, m, outcome == BattleOutcome::Won(0), partner)
                    .map_err(|e| checkpoint!("Result portraits unavailable: {e:#}"))
                    .ok()
            }),
        })
    }

    pub fn answer(&mut self, tick: u32) -> bool {
        if let Some(p) = &mut self.portraits
            && !p.rivals.is_empty()
            && p.answer.is_none()
        {
            p.answer = Some(tick);
            return true;
        }
        false
    }

    pub fn draw(&self, ui: &mut Ui, tick: u32, leave: u32) {
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 100., 2000.);
        for (n, row) in self.rows.iter().enumerate() {
            let delay = if row.label == 20 { 36 } else { 4 * n as u32 };
            let fall = (300. - tick.saturating_sub(delay) as f32 * 8.).max(0.);
            let y = 112.48 - 27.02 * n as f32 - fall;
            if y < -190. {
                continue;
            }
            let put = |id, x, z, look| {
                self.pieces.draw(
                    id,
                    look,
                    Affine3A::from_translation(Vec3::new(x, y, z)),
                    projection,
                    false,
                )
            };
            put(1, 0., -640.5, 0);
            put(row.label, -137.3306, -640., 0);
            if let Some(value) = row.amount {
                let share = row.unit == Some(26);
                self.number(
                    value,
                    y,
                    projection,
                    if share {
                        &[-9.0766, 1.6234, 12.3234, 27.4734, 38.1734]
                    } else {
                        &[-4.6266, 6.0734, 16.7734, 27.4734, 38.1734]
                    },
                    share,
                );
                if share {
                    put(29, 18.7534, -639.9, 0);
                }
                if let Some(unit) = row.unit {
                    put(unit, 43.3234, -640., 0);
                }
            }
            if let Some(value) = row.score {
                self.number(
                    value,
                    y,
                    projection,
                    &[75.0734, 85.7734, 96.4734, 107.1734, 117.8734],
                    false,
                );
                put(28, 123.0234, -640., 0);
            }
        }
        if leave < 30 {
            self.word(tick, leave, projection, ui);
        }
        if let Some(p) = &self.portraits {
            p.draw(tick, leave, projection);
        }
        if tick >= 74 {
            let x = 188. + 600. * (ASPECT - 4. / 3.) * 0.2679492;
            for (id, y, z) in [
                (58, 0., 0.),
                (59, 7.32, 0.5),
                (60 + (tick as usize / 16) % 2, -2.455, 0.25),
            ] {
                self.pieces.draw(
                    id,
                    0,
                    Affine3A::from_translation(Vec3::new(x, -145.32 + y, -600. + z)),
                    projection,
                    false,
                );
            }
        }
    }
    fn number(&self, value: i64, y: f32, projection: Mat4, places: &[f32; 5], share: bool) {
        let mut left = value.unsigned_abs().min(99999);
        for (n, &x) in places.iter().rev().enumerate() {
            let key = (left % 10) as usize + if value < 0 { 10 } else { 0 };
            self.pieces.draw(
                30,
                key,
                Affine3A::from_translation(Vec3::new(x, y, -640.)),
                projection,
                false,
            );
            left /= 10;
            if left == 0 && (!share || n >= 2) {
                if value < 0 {
                    self.pieces.draw(
                        70,
                        0,
                        Affine3A::from_translation(Vec3::new(x - 10.7, y, -640.)),
                        projection,
                        false,
                    );
                }
                break;
            }
        }
    }
    fn word(&self, tick: u32, leave: u32, projection: Mat4, ui: &mut Ui) {
        let x = -20. * leave as f32;
        if self.outcome == BattleOutcome::Draw {
            ui.centred(480. + x, 218., 82., "DRAW", GOLD);
            return;
        }
        let won = self.outcome == BattleOutcome::Won(0);
        let f = tick as f32;
        let size = match tick {
            0..=10 => 5. - 0.42 * f,
            11..=14 => 0.8 + 0.1 * (f - 10.),
            15..=18 => 1.2 - 0.1 * (f - 14.),
            19..=22 => 0.8 + 0.05 * (f - 18.),
            _ => 1.,
        };
        let beat = (tick.saturating_sub(22) as f32 * 6.).to_radians().sin();
        let scale = if won {
            Vec3::new(size + beat * 0.2, size - beat * 0.2, 1.)
        } else {
            Vec3::splat(size)
        };
        let turn = if won {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_z(beat * 0.07) * Quat::from_rotation_y(beat * 0.17)
        };
        let pos = Vec3::new(x, 15.26, -619.75);
        self.pieces.draw(
            if won { 35 } else { 36 },
            0,
            Affine3A::from_scale_rotation_translation(scale, turn, pos),
            projection,
            false,
        );
        if tick > 22 {
            for i in 0..3 {
                let age = (tick + i * 4) % 12;
                let a = if won {
                    ((tick + i * 4) / 12 * 79 + i * 55) as f32
                } else {
                    120. * i as f32 + 2.8125 * f
                }
                .to_radians();
                let s = if won { (2. - 0.25 * age as f32).max(0.) } else { 1. };
                let point = pos
                    + Vec3::new(
                        78. * a.cos(),
                        if won { 24. * a.sin() } else { 12. * (a * 4.).sin() },
                        3.,
                    );
                self.pieces.draw(
                    if won { 55 } else { 54 },
                    0,
                    Affine3A::from_scale_rotation_translation(
                        Vec3::splat(s),
                        Quat::from_rotation_z(a),
                        point,
                    ),
                    projection,
                    false,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rates_truncate_to_hundredths() {
        assert_eq!(percent(1, 3), 3333);
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(7, 7), 10000);
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_score_and_portrait_frames_match_the_single_player_board() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let (lib, _) = crate::cache::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        assert_eq!(percent(27, 36), 7500);
        assert_eq!(points(&lib, "score_gains", 453)?, 5000);
        assert_eq!(points(&lib, "score_losses", 0)?, 1000);
        for expression in [3, 4] {
            for id in 0..=13 {
                let file = scene(&lib, &format!("face{id:02x}{expression:02}_mdl.arc"))?;
                let pose = &file.pieces[0].animations[0];
                assert!(pose.length >= if expression == 3 { 53. } else { 34. });
            }
        }
        Ok(())
    }
}
