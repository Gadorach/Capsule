//! The mission board and the partner panel share the map's perspective
//! layer. Assemble the candidate squads once before accepting input.
use super::*;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(super) struct Settings {
    board: Part,
    opening: u32,
    shown: u32,
    aside: f32,
    goals: [usize; 3],
    goal: [f32; 3],
    arena: [f32; 3],
    picture: [f32; 3],
    parts: Vec<Part>,
    commanders: Vec<usize>,
    unknown: usize,
    faces: Faces,
}
#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
}
#[derive(Deserialize)]
struct Faces {
    bubble: usize,
    shadow: f32,
    turns: [f32; 4],
    ours_alone: [[f32; 3]; 1],
    ours_together: [[f32; 3]; 2],
    theirs_alone: [[f32; 3]; 1],
    theirs_together: [[f32; 3]; 2],
}
#[derive(Deserialize)]
pub(super) struct Icons {
    depth: f32,
    layouts: Vec<Vec<[f32; 3]>>,
    grid: Grid,
}
#[derive(Deserialize)]
struct Grid {
    x: f32,
    y: f32,
    columns: Vec<f32>,
    crowd: usize,
    gap: f32,
    crowded_gap: f32,
}
impl Icons {
    fn position(&self, count: usize, i: usize) -> [f32; 3] {
        if let Some(layout) = self.layouts.get(count - 1) {
            return layout[i];
        }
        let grid = &self.grid;
        let col = i % grid.columns.len();
        let row = 2 * (i / grid.columns.len()) + usize::from(col > 2);
        let gap = if count > grid.crowd {
            grid.crowded_gap
        } else {
            grid.gap
        };
        [grid.x + grid.columns[col], grid.y + row as f32 * gap, 1.]
    }
}
pub(super) struct Briefing {
    mission: usize,
    arena: Pieces,
    goal: Option<Pieces>,
    icons: Option<Pieces>,
    squads: BTreeMap<usize, Vec<usize>>,
    pub free: bool,
    pub choosing: bool,
    slide: u32,
    age: u32,
}

fn camera() -> Mat4 {
    opengl::perspective(30f32.to_radians(), ASPECT, 10., 3000.)
}
fn shifted([x, y, z]: [f32; 3], dx: f32) -> Affine3A {
    at(x + dx, y, z)
}

// These two pictures depend only on the selected mission. Partner squads
// must wait for the mission's opening Story steps.
pub(super) struct Artwork {
    arena: Pieces,
    goal: Option<Pieces>,
}

impl Artwork {
    pub fn prepare(game: &Game, index: usize) -> Result<Self> {
        let mission = &game.library.missions[&game.missions[index]];
        let picture = number(&mission.values, "picture");
        let load = |n: i64| -> Result<Pieces> {
            let file = screen::scene(&game.library, &format!("sts{n:02x}_mdl.arz"))?;
            Ok(Pieces::prepare(file, |i| usize::from(i == 0)))
        };
        let arena = load(arena(game, index))?;
        let goal = if picture >= 3 {
            Some(load(17 + picture - 3)?)
        } else {
            None
        };
        Ok(Self { arena, goal })
    }
}

impl Briefing {
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    pub fn load(game: &Game, s: &Campaign, index: usize, partners: &[usize]) -> Result<Self> {
        Self::assemble(game, s, index, partners, Artwork::prepare(game, index)?)
    }

    pub fn assemble(
        game: &Game,
        s: &Campaign,
        index: usize,
        partners: &[usize],
        art: Artwork,
    ) -> Result<Self> {
        let mission = &game.library.missions[&game.missions[index]];
        let Artwork { mut arena, mut goal } = art;
        arena.upload();
        if let Some(picture) = &mut goal {
            picture.upload();
        }
        let free = number(&mission.values, "sides") == 3;
        let mut squads = BTreeMap::new();
        let icons = if free {
            for &partner in partners {
                let squad = s.partner_squad(game, mission, partner)?;
                let ids: Vec<_> = squad
                    .iter()
                    .filter_map(|id| game.index.icons.get(id).copied())
                    .collect();
                squads.insert(partner, ids);
            }
            let needed = squads.values().flatten().copied().collect();
            Some(Pieces::miniatures(&game.library, &needed)?)
        } else {
            None
        };
        Ok(Self {
            mission: index,
            arena,
            goal,
            icons,
            squads,
            free,
            choosing: false,
            slide: 0,
            age: 0,
        })
    }
    // A confirm while the board unfolds completes the motion. A free
    // partner is selected separately, before committing to battle.
    pub fn open(&mut self) -> bool {
        if self.age < 20 {
            self.age = 20;
            return false;
        }
        if self.free && !self.choosing {
            self.choosing = true;
            return false;
        }
        !self.choosing || self.slide >= 16
    }
    pub fn cancel(&mut self) -> bool {
        std::mem::take(&mut self.choosing)
    }
    fn face(&self, map: &Map, number: Option<usize>, pos: [f32; 3], side: usize, dx: f32) {
        let settings = &map.panel;
        let faces = &settings.faces;
        let centre = shifted(pos, dx);
        let turn = Affine3A::from_rotation_z(faces.turns[side].to_radians());
        map.art.paint(
            faces.bubble,
            0,
            centre * at(0., faces.shadow, -2.) * turn,
            camera(),
            false,
            [0., 0., 0., 0.75],
        );
        map.art
            .draw(faces.bubble, 0, centre * at(0., 0., -1.) * turn, camera(), false);
        let piece = number
            .and_then(|n| settings.commanders.get(n).copied())
            .unwrap_or(settings.unknown);
        map.art.draw(piece, 0, centre, camera(), false);
    }
    fn partners(&self, map: &Map, ally: usize, share: f32) {
        let shift = -600. * (1. - share) - 120.;
        for (id, x, y, z) in [(68, -345., -60., -1752.), (69, -345., 115., -1748.)] {
            map.art.draw(id, 0, at(x + shift, y, z), camera(), false);
        }
        map.art.draw(
            70,
            ally.checked_sub(1).unwrap_or(13),
            at(-345. + shift, 115., -1747.),
            camera(),
            false,
        );
        if ally > 0 {
            map.art
                .draw(110 + ally, 0, at(-345. + shift, 225., -1749.), camera(), false);
        }
        if self.age % 70 < 50 {
            for (x, turn) in [(-470., 90f32), (-220., 270.)] {
                map.art.draw(
                    71,
                    0,
                    at(x + shift, 200., -1741.) * Affine3A::from_rotation_z(turn.to_radians()),
                    camera(),
                    false,
                );
            }
        }
        if let (Some(icons), Some(squad)) = (&self.icons, self.squads.get(&ally)) {
            for (i, &id) in squad.iter().enumerate() {
                let [x, y, size] = map.icons.position(squad.len(), i);
                icons.draw(
                    id,
                    0,
                    at(x + shift, y, map.icons.depth) * scale(size),
                    camera(),
                    false,
                );
            }
        }
    }
    pub fn draw(&mut self, map: &Map, game: &Game, s: &Campaign, ui: &mut Ui) -> Result<()> {
        self.age = self.age.wrapping_add(1);
        self.slide = if self.choosing {
            (self.slide + 1).min(16)
        } else {
            self.slide.saturating_sub(1)
        };
        let share = eased(self.slide, 16);
        let settings = &map.panel;
        let dx = settings.aside * share;
        let m = &game.library.missions[&game.missions[self.mission]];
        let v = &m.values;
        map.land(game, s, map.flight.count, ui, true);
        ui.overlay([0, 8, 20, 75]);
        map.backdrop(s, map.flight.count, false, self.slide == 0);
        if self.slide < 16 {
            map.portrait(0, 0, None, share);
        }
        if s.replaying() {
            map.title(game, self.mission, 380.)?;
        }
        let board = &settings.board;
        let pose = map.board_motion[self.age.min(settings.opening) as usize];
        map.art
            .draw(board.piece, 0, shifted(board.place, dx) * pose, camera(), false);
        if self.age >= settings.shown {
            let picture = number(v, "picture") as usize;
            self.arena
                .draw(0, 0, shifted(settings.arena, dx), camera(), false);
            if let Some(goal) = &self.goal {
                goal.draw(0, 0, shifted(settings.picture, dx), camera(), false);
            }
            map.art.draw(
                settings.goals[picture.min(2)],
                0,
                shifted(settings.goal, dx),
                camera(),
                false,
            );
            for part in &settings.parts {
                map.art
                    .draw(part.piece, 0, shifted(part.place, dx), camera(), false);
            }
            let faces = &settings.faces;
            let sides = number(v, "sides");
            if sides == 0 {
                self.face(map, Some(0), faces.ours_alone[0], 0, dx);
            } else {
                let commander = if self.free {
                    s.ally
                } else {
                    number(v, "ally") as usize
                };
                let second = if sides == 1 {
                    Some(0)
                } else if self.free && self.slide == 0 {
                    None
                } else {
                    Some(if commander == 0 { 15 } else { commander })
                };
                self.face(map, second, faces.ours_together[1], 1, dx);
                self.face(
                    map,
                    Some(if sides == 1 { commander } else { 0 }),
                    faces.ours_together[0],
                    0,
                    dx,
                );
            }
            let opponents: Vec<_> = v["opponents"]
                .as_array()
                .context("Mission opponents")?
                .iter()
                .filter_map(|v| usize::try_from(v.as_integer()?).ok())
                .collect();
            if opponents.len() < 2 || opponents[1] == 0 {
                self.face(map, opponents.first().copied(), faces.theirs_alone[0], 2, dx);
            } else {
                self.face(map, Some(opponents[1]), faces.theirs_together[1], 3, dx);
                self.face(map, Some(opponents[0]), faces.theirs_together[0], 2, dx);
            }
        }
        if self.slide > 0 {
            self.partners(map, s.ally, share);
        }
        if s.builds_force {
            let squad = s.squad(m);
            let cost: u32 = squad.iter().map(|&i| s.stock.units[i].cost).sum();
            let force = &s.stock.forces[s.stock.active];
            let info = if squad.is_empty() {
                format!(
                    "Force {:02}    Select a force within {} GF",
                    s.stock.active + 1,
                    s.budget(m)
                )
            } else {
                format!(
                    "Force {:02}   {}      {} ready     {cost} / {} GF",
                    s.stock.active + 1,
                    force.name,
                    squad.len(),
                    s.budget(m)
                )
            };
            ui.rect([190., 456., 580., 39.], DARK);
            ui.centred(480., 462., 25., &info, GOLD);
        }
        let confirm = if self.free && !self.choosing {
            "Choose partner"
        } else if s.builds_force {
            "Choose force"
        } else {
            "Fight"
        };
        let partner = if self.choosing {
            "Left/Right   Partner    "
        } else {
            ""
        };
        let force = if s.builds_force {
            "L/R   Force    Triangle   Edit    "
        } else {
            ""
        };
        ui.rect([0., 497., 960., 47.], DARK);
        ui.centred(
            480.,
            506.,
            24.,
            &format!("{partner}{force}Cross   {confirm}    Circle   Back"),
            WHITE,
        );
        Ok(())
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(map: &mut Map, game: &Game, s: &Campaign, ui: &mut Ui) -> Result<()> {
    let illustrated = game
        .missions
        .iter()
        .position(|id| number(&game.library.missions[id].values, "picture") >= 3)
        .context("Illustrated goal")?;
    for i in [0usize, 2, 4, 5, 8, illustrated] {
        let mut s = s.clone();
        let m = &game.library.missions[&game.missions[i]];
        s.place = number(&m.values, "place") as usize;
        s.ally = s.partners(m)[0];
        s.builds_force = i == 4;
        map.start(game, &s, Some(i));
        let mut panel = Briefing::load(game, &s, i, &s.partners(m))?;
        for tick in [5, 12, 20, 28, 36] {
            panel.age = tick - 1;
            if tick > 20 {
                if !panel.free {
                    break;
                }
                panel.choosing = true;
                panel.slide = tick - 21;
            }
            ui.begin();
            panel.draw(map, game, &s, ui)?;
            let label = if i == illustrated {
                format!("objective-{tick}")
            } else if i == 2 && tick == 20 {
                "story-brief".into()
            } else {
                format!("board-{}-{tick}", i + 1)
            };
            screenshot(ui, &format!("{label}.ppm"))?;
            ui.finish();
        }
    }
    Ok(())
}
