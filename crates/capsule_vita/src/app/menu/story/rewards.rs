//! Reward scenes use a single clock for the camera, set and followers.
//! All inventory updates have already happened when a receipt arrives.
use super::*;
use crate::{
    campaign::{Reward, RewardKind},
    render::screen::{Figure, Motion},
};
use capsule_model::scene::{SceneFile, ScenePiece};

const REVEAL: u32 = 539;
const NAME: u32 = 606;
const STILL: u32 = 660;
const COLOURS: [&str; 6] = ["normal", "alternate", "gold", "silver", "crystal", "black"];

struct Actor {
    figure: Figure,
    piece: usize,
    size: f32,
    pose: bool,
}
struct Crystal {
    pieces: Pieces,
    colour: usize,
    // Piece, joint, and the part of the crystal set that hangs from it.
    anchors: Vec<(usize, usize, usize)>,
}
struct Scene {
    motion: Motion,
    power_up: bool,
    end: u32,
    gun: Option<Pieces>,
    actors: Vec<Actor>,
    crystal: Option<Crystal>,
    plate: Option<Pieces>,
    label: Option<(Pieces, usize, usize, usize)>,
}
fn archive(game: &Game, entry: usize) -> Result<SceneFile> {
    game.library
        .model(&AssetReference::inside("gets.pzz".to_owned().try_into()?, entry))
        .with_context(|| format!("Reward scene {entry}"))
}
fn branch_end(piece: &ScenePiece, branch: usize) -> Result<usize> {
    let children = |parent| {
        piece
            .skeleton
            .joints
            .iter()
            .enumerate()
            .filter_map(move |(index, j)| (j.parent == Some(parent)).then_some(index))
    };
    let mut end = children(0).nth(branch).context("Missing crystal branch")?;
    while let Some(child) = children(end).next() {
        end = child;
    }
    Ok(end)
}
impl Scene {
    fn load(game: &Game, reward: &Reward) -> Result<Self> {
        let id = reward.borg.as_str();
        let colour = COLOURS
            .iter()
            .position(|&name| name == reward.colour)
            .context("Reward colour")?;
        let entry = match reward.kind {
            RewardKind::Whole => 0,
            RewardKind::Part(_) => 1,
            RewardKind::Combined(n @ 2..=5) => n as usize,
            RewardKind::Combined(_) => anyhow::bail!("Unsupported crystal count"),
            RewardKind::PowerUp => 6,
        };
        let mut file = archive(game, entry)?;
        let end = file
            .camera
            .as_ref()
            .and_then(|c| c.animations.first())
            .context("Reward camera track")?
            .length as u32;
        ensure!(end > STILL, "Short reward sequence");
        let gun = if entry < 2 {
            Some(Pieces::new(archive(game, 7)?, |i| if i == 0 { 28 } else { 0 }))
        } else {
            None
        };
        let mut actors = vec![];
        let mut plate = None;
        let mut label = None;
        if entry != 1 {
            for &(piece, borg) in &[(if entry == 0 { 7 } else { 6 }, id), (5, "pl0615")] {
                if piece == 5 && entry != 6 {
                    continue;
                }
                let figure = FigureData::reward(game, borg, &reward.colour)?.upload().finish();
                let definition = &figure.borg.unit().profile().borg;
                if entry != 6 {
                    let plate_id = if entry == 0 { 9 } else { 8 };
                    if let Some(key) = definition.name_pictures.get("reward") {
                        let name: SceneFile = game.library.model(key)?;
                        if let Some(picture) = name.picture_of(0).or_else(|| name.model.textures.first())
                            && let Some(mut single) = file.repainted_piece(plate_id, picture.clone())
                        {
                            single.pieces[0].hidden_joints.clear();
                            plate = Some(Pieces::new(single, |_| 1));
                        }
                    }
                }
                let size = if entry == 6 { 1. } else { definition.sheet.size };
                let pose = definition.sequences.contains_key("victory");
                actors.push(Actor {
                    figure,
                    piece,
                    size,
                    pose,
                });
            }
        }
        let crystal = if matches!(entry, 1..=5) {
            let name = if id == "pl0204" {
                "it020d_mdl.arz".into()
            } else {
                format!("it{}_mdl.arz", id.strip_prefix("pl").context("Crystal borg")?)
            };
            let file_part = screen::scene(&game.library, &name)?;
            let pieces = Pieces::sampled(
                file_part,
                |i| if i == colour { 5 } else { usize::from(i == 6) },
                |_, n| [0., n as f32, 0.],
            );
            let mut anchors = vec![];
            if let RewardKind::Part(part) = reward.kind {
                anchors.push((7, 0, part.saturating_sub(1) as usize));
                let recipe = &game.table("borg_recipes")?.values[id];
                let number = recipe["number"].as_integer().context("Data Crystal number")? as usize;
                // Only these three pieces are front-of-camera labels.
                let mut labels = file.clone();
                for p in labels.pieces.iter_mut().skip(9) {
                    p.hidden_joints.clear();
                    for a in &mut p.animations {
                        a.visibility.clear();
                    }
                }
                let art = Pieces::new(labels, |i| match i {
                    9 => 1,
                    10 => 8,
                    11 => 10,
                    _ => 0,
                });
                label = Some((art, number, colour, part.saturating_sub(1) as usize));
            } else {
                for i in 0..entry {
                    anchors.push((0, branch_end(&file.pieces[0], i)?, i));
                }
            }
            let mut pieces = pieces;
            pieces.upload();
            Some(Crystal {
                pieces,
                colour,
                anchors,
            })
        } else {
            None
        };
        if entry == 1 {
            file.model.meshes.retain(|m| m.part < 9);
        }
        Ok(Self {
            motion: Motion::new(file),
            power_up: entry == 6,
            end,
            gun,
            actors,
            crystal,
            plate,
            label,
        })
    }
    fn draw(&mut self, tick: u32) -> Result<()> {
        let (camera, fov) = self.motion.sample(tick as f32)?;
        self.motion.draw(false);
        if let Some(gun) = &self.gun
            && let Some(root) = self.motion.joint(6, 0)
        {
            gun.draw(0, (tick % 28) as usize, root, camera, true);
        }
        for actor in &mut self.actors {
            if actor.pose && tick > 580 {
                actor.figure.borg.play("victory")?;
                actor.pose = false;
            }
            let position = self.motion.joint(actor.piece, 0);
            let place = position.unwrap_or_default() * scale(actor.size);
            if position.is_some() {
                actor.figure.draw(camera, place);
            }
            if self.power_up && actor.piece == 6 && tick >= 522 {
                let pose = actor.figure.borg.pose();
                let head = place * pose.placement.inverse() * pose.joint(Some(12));
                self.motion.attach(4, head, camera, tick as f32);
            }
            actor.figure.borg.advance(place)?;
        }
        if let Some(c) = &self.crystal {
            for &(piece, joint, part) in &c.anchors {
                if let Some(place) = self.motion.joint(piece, joint) {
                    c.pieces.draw(c.colour, part, place, camera, true);
                    // Face the camera but write depth so the moving backdrop
                    // cannot erase the miniature inside the crystal.
                    c.pieces.draw(6, 0, self.motion.billboard(place), camera, true);
                }
            }
        }
        self.motion.draw(true);
        if tick >= NAME {
            if let Some(plate) = &self.plate {
                plate.draw(0, 0, plate.place(0), camera, false);
            }
            if let Some((art, number, colour, part)) = &self.label {
                let front = opengl::perspective(fov.to_radians(), ASPECT, 1., 2000.);
                let label = |i, look, x, y| art.draw(i, look, at(x, y, -222.191), front, false);
                label(9, 0, 0., -46.484);
                label(10, [7, 0, 5, 6, 2, 1][*colour], -13., -55.011);
                for (i, div) in [100, 10, 1].into_iter().enumerate() {
                    label(11, number / div % 10, i as f32 * 6. - 6., -55.011);
                }
                label(10, *part, 13., -55.011);
            }
        }
        Ok(())
    }
}
fn next(frame: u32, start: bool, end: u32) -> u32 {
    let mut n = frame + 1;
    if start {
        n = if n < REVEAL { REVEAL } else { n.max(STILL) };
    }
    if n >= end { STILL } else { n }
}
pub(super) fn show(
    game: &Game,
    items: &[Reward],
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<bool> {
    for reward in items {
        audio.end_voices(4);
        ui.message("Battle rewards", "Preparing the reveal...");
        let mut scene = match Scene::load(game, reward) {
            Ok(scene) => scene,
            Err(e) => {
                checkpoint!("Reward presentation unavailable: {e:#}");
                let name = game
                    .index
                    .entries
                    .get(&reward.borg)
                    .map(|e| e.name.as_str())
                    .filter(|name| name.is_ascii())
                    .unwrap_or(reward.borg.as_str());
                let what = match reward.kind {
                    RewardKind::Whole => "New borg".to_owned(),
                    RewardKind::Part(n) => format!("Data Crystal {n}"),
                    RewardKind::Combined(n) => format!("Combined {n} crystals"),
                    RewardKind::PowerUp => "Power up".to_owned(),
                };
                loop {
                    pad.read();
                    if pad.pressed & QUIT != 0 {
                        return Ok(false);
                    }
                    if pad.pressed & (START | CROSS | CIRCLE) != 0 {
                        break;
                    }
                    ui.message(
                        "Battle rewards",
                        &format!("{what}: {name} ({})    /    Cross to continue", reward.colour),
                    );
                }
                continue;
            }
        };
        audio.music(&game.library, 18, 1.);
        let jingle = match reward.kind {
            RewardKind::Whole => Some(2108),
            RewardKind::Part(_) => None,
            RewardKind::Combined(_) => Some(2110),
            RewardKind::PowerUp => Some(2111),
        };
        if let Some(n) = jingle {
            audio.jingle(&game.library, n);
        }
        let mut tick = 0;
        let mut wait = 10;
        let mut leaving = None;
        loop {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            let skip = pad.pressed & START != 0;
            ui.begin();
            if wait > 0 && !skip {
                wait -= 1;
                ui.finish();
                continue;
            }
            wait = 0;
            if leaving.is_none() && tick >= STILL && pad.pressed & (CROSS | CIRCLE) != 0 {
                leaving = Some(0);
                audio.fade();
            }
            if skip && tick + 1 < REVEAL {
                audio.jingle(
                    &game.library,
                    if reward.kind == RewardKind::PowerUp {
                        2112
                    } else {
                        2109
                    },
                );
            }
            tick = next(tick, skip, scene.end);
            scene.draw(tick)?;
            if let Some(age) = &mut leaving {
                *age += 1;
                ui.overlay([0, 0, 0, ((*age).min(32) * 255 / 32) as u8]);
            }
            ui.finish();
            if leaving == Some(36) {
                break;
            }
        }
    }
    Ok(true)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(in crate::app::menu) fn capture(game: &Game, ui: &mut Ui) -> Result<()> {
    for (id, kind) in [
        ("pl0000", RewardKind::Whole),
        ("pl0006", RewardKind::Part(2)),
        ("pl0006", RewardKind::Combined(2)),
        ("pl0007", RewardKind::Combined(3)),
        ("pl000a", RewardKind::Combined(4)),
        ("pl0504", RewardKind::Combined(5)),
        ("pl0629", RewardKind::PowerUp),
    ] {
        let reward = Reward {
            borg: id.parse()?,
            colour: "normal".into(),
            kind,
        };
        let mut scene = Scene::load(game, &reward)?;
        let samples = [0, 120, 300, 500, 539, 581, 606, 660, 720];
        let continuous = std::env::var_os("CAPSULE_FULL_REWARDS").is_some();
        for frame in 0..scene.end {
            if !continuous && !samples.contains(&frame) {
                continue;
            }
            ui.begin();
            scene.draw(frame)?;
            if samples.contains(&frame) {
                screenshot(
                    ui,
                    &format!(
                        "reward-{}-{frame}.ppm",
                        match kind {
                            RewardKind::Whole => 0,
                            RewardKind::Part(_) => 1,
                            RewardKind::Combined(n) => n,
                            RewardKind::PowerUp => 6,
                        }
                    ),
                )?;
            }
            ui.finish();
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_to_reveal_then_hold_for_confirmation() {
        assert_eq!(next(42, true, 839), 539);
        assert_eq!(next(539, true, 839), 660);
        assert_eq!(next(838, false, 839), 660);
        assert_eq!(next(700, true, 839), 701);
    }
}
