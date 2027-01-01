//! Campaign cut-ins. The simulation advances both portraits and asks for
//! the reply on the same tick, even if a display snapshot is skipped.
use anyhow::{Context, Result, ensure};
use capsule_content::{asset::PictureReference, definition::common::DefinitionId, library::ContentLibrary};
use capsule_simulation::{battle::Battle, unit::UnitId};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(crate) struct Settings {
    pub pictures: Vec<PictureReference>,
    pub area: [u32; 4],
    pub stretch: f32,
    pub player: usize,
    shift: f32,
    ticks: u32,
}

#[derive(Clone, Copy, Deserialize)]
struct Way {
    speed: f32,
    acceleration: f32,
    first: f32,
    drift: f32,
    last: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Portrait {
    pub number: usize,
    pub x: f32,
}

pub(crate) struct Call {
    pub unit: UnitId,
    pub occasion: &'static str,
    pub variant: Option<usize>,
}

enum Phase {
    Arriving,
    Waiting(u32),
    Leaving,
}

struct Slide {
    unit: UnitId,
    number: usize,
    way: Way,
    x: f32,
    speed: f32,
    phase: Phase,
}

impl Slide {
    fn advance(&mut self, wait: u32) -> bool {
        self.x += self.speed;
        if let Phase::Waiting(left) = &mut self.phase {
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.phase = Phase::Leaving;
                self.speed = self.way.speed;
            }
            return true;
        }
        let arriving = matches!(self.phase, Phase::Arriving);
        let aim = if arriving { self.way.first } else { self.way.last };
        let passed = if self.speed > 0. {
            self.x >= aim
        } else {
            self.x <= aim
        };
        if passed {
            if !arriving {
                return false;
            }
            self.phase = Phase::Waiting(wait);
            self.speed = self.way.drift;
        }
        // The first drift step includes acceleration, the rest do not.
        self.speed += self.way.acceleration;
        true
    }
}

pub(crate) struct Show {
    pub settings: Settings,
    ways: [Way; 4],
    commanders: BTreeMap<DefinitionId, usize>,
    team: Option<usize>,
    slides: [Option<Slide>; 2],
}

impl Show {
    pub fn load(lib: &ContentLibrary) -> Result<Self> {
        let settings: Settings = lib
            .free_tables
            .get(&"burst_portraits".parse()?)
            .context("Missing burst portraits")?
            .values
            .clone()
            .try_into()?;
        ensure!(
            settings.player < settings.pictures.len(),
            "Missing player portrait"
        );
        let ways = &lib
            .free_tables
            .get(&"burst_slides".parse()?)
            .context("Missing burst slides")?
            .rows;
        ensure!(ways.len() == 4, "Expected two pairs of burst slides");
        let way = |i: usize| ways[i].clone().try_into::<Way>();
        let commanders = lib
            .commanders
            .iter()
            .filter_map(|(id, commander)| {
                let n = usize::try_from(commander.number?).ok()?;
                (n < settings.pictures.len()).then(|| (id.clone(), n))
            })
            .collect();
        Ok(Self {
            settings,
            ways: [way(0)?, way(1)?, way(2)?, way(3)?],
            commanders,
            team: None,
            slides: [None, None],
        })
    }

    pub fn number(&self, id: &DefinitionId) -> Option<usize> {
        self.commanders.get(id).copied()
    }

    fn slide(&self, unit: UnitId, number: usize, rank: usize) -> Slide {
        let way = self.ways[rank];
        Slide {
            unit,
            number,
            way,
            x: self.ways[rank ^ 1].last,
            speed: way.speed,
            phase: Phase::Arriving,
        }
    }

    fn start(&mut self, battle: &Battle, team: usize) -> Option<Call> {
        let (player, unit) = battle
            .units()
            .find(|(_, u)| u.spawn().mind.is_none())
            .or_else(|| battle.units().find(|(_, u)| u.spawn().team == 0))?;
        if unit.spawn().team != team {
            return None;
        }
        let own = unit
            .spawn()
            .commander
            .as_ref()
            .and_then(|id| self.number(id))
            .unwrap_or(self.settings.player);
        let mut friends = battle
            .units()
            .filter(|(id, u)| *id != player && u.spawn().team == team && !u.state().is_gone)
            .map(|(id, u)| {
                let number = match &u.spawn().commander {
                    Some(id) => self.number(id),
                    None => u.spawn().mind.is_none().then_some(self.settings.player),
                };
                (id, number)
            })
            .peekable();
        let Some(&(_, called)) = friends.peek() else {
            self.slides[0] = Some(self.slide(player, own, 2));
            return Some(Call {
                unit: player,
                occasion: "burst",
                variant: None,
            });
        };
        // The first ally is called. The first one with a portrait answers,
        // even if the first ally has no portrait of their own.
        let answer = friends.find_map(|(id, n)| Some((id, n.filter(|&n| n > 0)?)));
        self.slides[0] = Some(self.slide(player, own, 0));
        self.slides[1] = answer.map(|(id, n)| self.slide(id, n, 1));
        Some(Call {
            unit: player,
            occasion: "partner_burst",
            variant: Some(called?),
        })
    }

    pub fn advance(&mut self, battle: &Battle, shown: Option<usize>) -> Option<Call> {
        let mut call = None;
        if self.team != shown {
            self.team = shown;
            self.slides = [None, None];
            call = self.start(battle, shown?);
        }
        for (i, slot) in self.slides.iter_mut().enumerate() {
            let Some(slide) = slot else { continue };
            let waiting = matches!(slide.phase, Phase::Waiting(_));
            if !slide.advance(self.settings.ticks) {
                *slot = None;
            } else if i == 1 && waiting && matches!(slide.phase, Phase::Leaving) {
                call = Some(Call {
                    unit: slide.unit,
                    occasion: "burst_answer",
                    variant: None,
                });
            }
        }
        call
    }

    pub fn portraits(&self) -> [Option<Portrait>; 2] {
        self.slides.each_ref().map(|slot| {
            slot.as_ref().map(|slide| Portrait {
                number: slide.number,
                x: slide.x + self.settings.shift,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn slides_follow_the_desktop_script_and_all_pictures_fit() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let show = Show::load(&game.library)?;
        let [x, y, width, height] = show.settings.area;
        assert_eq!(show.settings.pictures.len(), 14);
        for pic in &show.settings.pictures {
            let file = game
                .library
                .model::<capsule_model::scene::SceneFile>(&pic.scene)?;
            let image = file.picture_of(pic.piece).context("burst portrait")?;
            assert!(image.width >= x + width && image.height >= y + height);
            assert!(image.pixels.chunks_exact(4).any(|v| v[3] == 0));
            assert!(image.pixels.chunks_exact(4).any(|v| v[3] == 255));
        }
        let engine = rhai::Engine::new();
        let script = engine.compile(concat!(
            include_str!("../../../content/definitions/scripts/burst_portraits.rhai"),
            r#"
            fn picture(pic, area) { #{ x:0.0, width:1.0 } }
            let state = #{ settings:settings, ways:ways, layer:#{}, slides:[] };
            state.portraits_add(0, 0, rank);
            let slide = state.slides[0];
            let positions = [];
            for t in 0..120 {
                if !slide.slide_move(settings, 1.0) { break; }
                positions.push([slide.actor.x, slide.state]);
            }
            positions
            "#
        ))?;
        let mut selection = game.defaults();
        selection.mission = Some(0);
        let scene = game.start(selection, 17)?;
        let player = scene.player().context("player")?;
        for rank in 0..3 {
            let mut scope = rhai::Scope::new();
            scope.push("rank", rank as i64);
            scope.push_dynamic(
                "settings",
                rhai::serde::to_dynamic(&game.table("burst_portraits")?.values)?,
            );
            scope.push_dynamic(
                "ways",
                rhai::serde::to_dynamic(&game.table("burst_slides")?.rows)?,
            );
            let result = engine.eval_ast_with_scope::<rhai::Dynamic>(&mut scope, &script)?;
            let positions: Vec<(f32, String)> = rhai::serde::from_dynamic(&result)?;
            let mut slide = show.slide(player, 0, rank);
            assert!((40..60).contains(&positions.len()));
            for (tick, (x, state)) in positions.iter().enumerate() {
                assert!(slide.advance(show.settings.ticks));
                assert!((slide.x + show.settings.shift - x).abs() < 0.001, "{rank}:{tick}");
                assert_eq!(matches!(slide.phase, Phase::Leaving), state == "leaving");
            }
            assert!(!slide.advance(show.settings.ticks));
            eprintln!("Burst rank {rank}: {} desktop frames matched", positions.len());
        }
        Ok(())
    }
}
