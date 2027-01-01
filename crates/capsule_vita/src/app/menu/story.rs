use super::*;
use crate::{
    campaign::{Awards, Campaign, Gifts, Store, number},
    render::screen::{self, Pieces},
};
use capsule_content::{
    asset::AssetReference,
    definition::{campaign::StoryStep, common::DefinitionId as Id},
};
use capsule_model::text::{TextFile, TextToken};
use serde::Deserialize;
mod conversation;
pub(super) mod rewards;
use conversation::{Line, Settings, WIDTHS};

pub(super) enum Action {
    Back,
    Replay,
    Fight(usize),
    Quit,
}
pub(crate) struct Session {
    store: Store,
    pub campaign: Campaign,
    battle: Option<usize>,
    resume: bool,
    after: Option<(usize, bool, Awards)>,
}
impl Session {
    pub(super) fn open(game: &Game) -> Result<Self> {
        let (store, saved) = Store::open(game)?;
        let campaign = match saved {
            Some(story) => story,
            None => Campaign::new(game, micros() as u32)?,
        };
        Ok(Self {
            store,
            campaign,
            battle: None,
            resume: false,
            after: None,
        })
    }
    pub fn take_battle(&mut self) -> Option<usize> {
        self.battle.take()
    }
    pub fn finish(&mut self, game: &Game, index: usize, scene: &crate::game::Match, won: bool) -> Result<()> {
        let id = &game.missions[index];
        let squad = self.campaign.squad(&game.library.missions[id]);
        let player = scene
            .battle
            .units()
            .find(|(_, u)| u.state().team == 0 && u.spawn().mind.is_none())
            .context("Campaign player")?
            .0;
        let fought: Vec<_> = scene
            .battle
            .fought(player)
            .filter_map(|i| squad.get(i).copied())
            .collect();
        let mut next = self.campaign.clone();
        let awards = next.finish(game, id, won, &fought, &scene.defeated)?;
        self.after = Some((index, won, awards));
        self.campaign = next;
        self.store.write(game, &self.campaign)
    }
    pub(super) fn run(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        force: bool,
    ) -> Result<Action> {
        if force {
            if !garage::edit(game, pad, ui, audio, &mut self.campaign)? {
                return Ok(Action::Quit);
            }
            self.store.write(game, &self.campaign)?;
            return Ok(Action::Back);
        }
        let mut first = false;
        if !std::mem::take(&mut self.resume) {
            let mut row = usize::from(!self.campaign.begun);
            let mut confirm = false;
            loop {
                pad.read();
                let b = pad.pressed;
                if b & QUIT != 0 {
                    return Ok(Action::Quit);
                }
                if b & CIRCLE != 0 {
                    if !confirm {
                        return Ok(Action::Back);
                    }
                    confirm = false;
                }
                if b & (UP | DOWN) != 0 && !confirm {
                    row = wrap(row, if b & DOWN != 0 { 1 } else { -1 }, 3);
                    if row == 0 && !self.campaign.begun {
                        row = if b & DOWN != 0 { 1 } else { 2 };
                    }
                    audio.sound(119);
                }
                if b & (CROSS | START) != 0 {
                    if row == 2 {
                        return Ok(Action::Replay);
                    }
                    if row == 1 && self.campaign.begun && !confirm {
                        confirm = true;
                    } else {
                        if row == 1 && self.campaign.begun {
                            self.campaign = Campaign::new(game, micros() as u32)?;
                        } else if self.campaign.over {
                            self.campaign = self.campaign.next_round(game)?;
                        }
                        first = !self.campaign.begun;
                        self.campaign.begun = true;
                        self.store.write(game, &self.campaign)?;
                        audio.sound(122);
                        break;
                    }
                }
                ui.begin();
                ui.overlay([21, 55, 100, 255]);
                ui.centred(480., 52., 56., "STORY", GOLD);
                for (i, label) in [
                    if self.campaign.over {
                        "Next playthrough"
                    } else {
                        "Continue"
                    },
                    "New Game",
                    "Mission Test",
                ]
                .iter()
                .enumerate()
                {
                    let y = 156. + i as f32 * 76.;
                    ui.rect(
                        [242., y, 476., 62.],
                        if row == i { [216, 84, 20, 255] } else { DARK },
                    );
                    ui.centred(
                        480.,
                        y + 10.,
                        38.,
                        label,
                        if i == 0 && !self.campaign.begun {
                            [112, 131, 141, 255]
                        } else {
                            WHITE
                        },
                    );
                }
                let info = if confirm {
                    "Replace Story progress and all forces?   Cross: Yes     Circle: No".into()
                } else if row == 2 {
                    "Choose any mission without changing your save".into()
                } else {
                    format!(
                        "{}    /    {} battles    /    {} GF energy    /    {} borgs",
                        self.campaign.name,
                        self.campaign.battles,
                        self.campaign.energy,
                        self.campaign.stock.units.len()
                    )
                };
                ui.centred(480., 423., 28., &info, GOLD);
                ui.finish();
            }
        }
        ui.message("Story", "Loading the town and characters...");
        let map = Map::load(game)?;
        let s = &mut self.campaign;
        let mut input = Repeat::default();
        let mut selected = first.then_some(0usize);
        let mut tick = 0u32;
        if let Some((index, won, awards)) = self.after.take() {
            let mission = &game.library.missions[&game.missions[index]];
            if !rewards::show(game, &awards.drops, pad, ui, audio)? {
                return Ok(Action::Quit);
            }
            if !map.dialogue(
                game,
                s,
                if won {
                    &mission.after_win
                } else {
                    &mission.after_loss
                },
                &awards.gifts,
                pad,
                ui,
                audio,
            )? {
                return Ok(Action::Quit);
            }
            self.store.write(game, s)?;
            if s.over {
                loop {
                    pad.read();
                    if pad.pressed & QUIT != 0 {
                        return Ok(Action::Quit);
                    }
                    if pad.pressed & (CROSS | START | CIRCLE) != 0 {
                        break;
                    }
                    ui.begin();
                    ui.centred(480., 60., 52., "Story complete!", GOLD);
                    ui.centred(
                        480.,
                        196.,
                        38.,
                        &format!("{} victories     {} defeats", s.battles - s.losses, s.losses),
                        WHITE,
                    );
                    ui.centred(
                        480.,
                        268.,
                        38.,
                        &format!("{} borgs     {} points", s.stock.units.len(), s.score),
                        WHITE,
                    );
                    ui.centred(
                        480.,
                        433.,
                        28.,
                        &format!(
                            "{} Data Crystals     /     {} GF energy",
                            s.stock.crystals.len(),
                            s.energy
                        ),
                        BLUE,
                    );
                    ui.centred(480., 488., 25., "Cross   Continue", WHITE);
                    ui.finish();
                }
                return Ok(Action::Back);
            }
        }
        let mut heard = None;
        loop {
            if let Some(id) = s.immediate(game) {
                let gifts = s.event(game, &id)?;
                if !map.dialogue(game, s, &game.library.events[&id].steps, &gifts, pad, ui, audio)? {
                    return Ok(Action::Quit);
                }
                self.store.write(game, s)?;
                heard = None;
                continue;
            }
            if heard != Some(s.music) {
                audio.music(&game.library, s.music, 1.);
                heard = Some(s.music);
            }
            let missions = map.missions(game, s, s.place);
            pad.read();
            let b = pad.pressed | input.read(pad);
            if b & QUIT != 0 {
                return Ok(Action::Quit);
            }
            if b & CIRCLE != 0 {
                if selected.take().is_none() {
                    self.store.write(game, s)?;
                    return Ok(Action::Back);
                }
                audio.sound(123);
            } else if b & TRIANGLE != 0 && s.builds_force {
                if !garage::edit(game, pad, ui, audio, s)? {
                    return Ok(Action::Quit);
                }
                self.store.write(game, s)?;
                heard = None;
            } else if let Some(row) = selected {
                if b & (UP | DOWN | LEFT | RIGHT) != 0 && !missions.is_empty() {
                    let step = if b & LEFT != 0 {
                        -5
                    } else if b & RIGHT != 0 {
                        5
                    } else if b & DOWN != 0 {
                        1
                    } else {
                        -1
                    };
                    selected = Some(wrap(row, step, missions.len()));
                    audio.sound(119);
                } else if first || b & (CROSS | START) != 0 {
                    first = false;
                    let Some(&index) = missions.get(row) else {
                        selected = None;
                        continue;
                    };
                    let id = &game.missions[index];
                    let m = &game.library.missions[id];
                    let gifts = s.steps(game, &m.before)?;
                    if !map.dialogue(game, s, &m.before, &gifts, pad, ui, audio)? {
                        return Ok(Action::Quit);
                    }
                    let partners = s.partners(m);
                    let mut partner = partners.iter().position(|&n| n == s.ally).unwrap_or(0);
                    loop {
                        pad.read();
                        let b = pad.pressed;
                        if b & QUIT != 0 {
                            return Ok(Action::Quit);
                        }
                        if b & CIRCLE != 0 {
                            heard = None;
                            break;
                        }
                        if b & (LEFT | RIGHT) != 0 {
                            partner = wrap(partner, if b & RIGHT != 0 { 1 } else { -1 }, partners.len());
                            audio.sound(119);
                        }
                        s.ally = partners[partner];
                        if s.builds_force {
                            if b & TRIANGLE != 0 {
                                if !garage::edit(game, pad, ui, audio, s)? {
                                    return Ok(Action::Quit);
                                }
                                self.store.write(game, s)?;
                            }
                            if b & (L | R) != 0 {
                                s.stock.active = wrap(
                                    s.stock.active,
                                    if b & R != 0 { 1 } else { -1 },
                                    s.stock.forces.len(),
                                );
                                audio.sound(119);
                            }
                        }
                        if b & (CROSS | START) != 0 {
                            if s.squad(m).is_empty() {
                                audio.sound(125);
                                continue;
                            }
                            self.store.write(game, s)?;
                            self.battle = Some(index);
                            self.resume = true;
                            audio.sound(124);
                            return Ok(Action::Fight(index));
                        }
                        ui.begin();
                        map.draw(game, s, tick, ui);
                        map.briefing(game, s, index, ui)?;
                        ui.finish();
                        tick = tick.wrapping_add(1);
                    }
                }
            } else if b & (CROSS | START) != 0 {
                if let Some((id, place)) = s.waiting(game)
                    && place == s.place
                {
                    let gifts = s.event(game, &id)?;
                    if !map.dialogue(game, s, &game.library.events[&id].steps, &gifts, pad, ui, audio)? {
                        return Ok(Action::Quit);
                    }
                    self.store.write(game, s)?;
                    heard = None;
                    continue;
                }
                if missions.is_empty() {
                    audio.sound(125)
                } else {
                    selected = Some(0);
                    audio.sound(122)
                }
            } else if let Some(direction) = [DOWN, UP, RIGHT, LEFT].iter().position(|mask| b & mask != 0)
                && s.travel(game, direction)?
            {
                audio.sound(119);
            }
            ui.begin();
            map.draw(game, s, tick, ui);
            if let Some(row) = selected {
                map.list(game, &missions, row, ui)?;
            }
            ui.finish();
            tick = tick.wrapping_add(1);
        }
    }
}

#[derive(Deserialize)]
struct Layout {
    places: Vec<Place>,
    camera: Camera,
}
#[derive(Deserialize)]
struct Place {
    piece: usize,
    position: [f32; 3],
    ring: i32,
    cursor: i32,
    zone: usize,
    turn: f32,
    is_seen: Option<bool>,
}
#[derive(Deserialize)]
struct Camera {
    zones: Vec<Zone>,
}
#[derive(Deserialize)]
struct Pictures {
    darken: u32,
    stay: u32,
    wait: u32,
    leave: u32,
}
impl Pictures {
    fn opacity(&self, frame: u32, leaving: Option<u32>) -> u8 {
        if let Some(start) = leaving {
            ((frame - start).min(self.leave) * 255 / self.leave) as u8
        } else {
            (self.darken.saturating_sub(frame) * 255 / self.darken) as u8
        }
    }
}
#[derive(Deserialize)]
struct Zone {
    focus: [f32; 3],
    pitch: f32,
    yaw: f32,
    distance: f32,
}
struct Map {
    pictures: Pictures,
    scene: Settings,
    by_place: Vec<Vec<usize>>,
    titles: std::cell::RefCell<Option<(usize, Pieces)>>,
    spacing: f32,
    art: Pieces,
    layout: Layout,
    messages: TextFile,
    palette: capsule_content::definition::PaletteDefinition,
}

fn flat() -> Mat4 {
    opengl::orthographic(0., 960., -544., 0., -100., 100.)
}
fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}
fn scale(size: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::splat(size))
}

impl Map {
    fn load(game: &Game) -> Result<Self> {
        let settings: toml::Table = toml::from_str(include_str!(
            "../../../../../content/definitions/screens/campaign.toml"
        ))?;
        let layout: Layout = settings["values"]["map"].clone().try_into()?;
        let mut by_place = vec![Vec::new(); layout.places.len()];
        for (i, id) in game.missions.iter().enumerate() {
            let place = number(&game.library.missions[id].values, "place") as usize;
            by_place.get_mut(place).context("Mission outside map")?.push(i);
        }
        let scene = screen::scene(&game.library, "story00_mdl.arc")?;
        let mut art = Pieces::sampled(
            scene,
            |i| match i {
                0..=45 | 48 | 49 | 54 | 72 | 74..=83 | 86..=88 | 139 | 140 | 159 | 160 => 1,
                73 | 84 | 85 => 3,
                95 | 96 => WIDTHS * 2,
                97 => 2,
                46 => 16,
                47 | 55 => 2,
                50 => 17,
                161 => 10,
                _ => 0,
            },
            |i, n| match i {
                95 | 96 => [0., (n / WIDTHS) as f32, (n % WIDTHS) as f32 * 0.5],
                _ => [n as f32; 3],
            },
        );
        art.upload();
        let messages: TextFile = game
            .library
            .assets
            .decode(&AssetReference::whole("msg00.mdt".to_owned().try_into()?))?;
        let palette = game
            .library
            .palettes
            .values()
            .next()
            .context("Missing story palette")?
            .clone();
        Ok(Self {
            pictures: settings["values"]["pictures"].clone().try_into()?,
            scene: settings["values"]["scene"].clone().try_into()?,
            by_place,
            titles: Default::default(),
            spacing: game.library.letter_width,
            art,
            layout,
            messages,
            palette,
        })
    }
    fn missions(&self, game: &Game, s: &Campaign, place: usize) -> Vec<usize> {
        self.by_place[place]
            .iter()
            .copied()
            .filter(|&i| s.available(&game.missions[i]))
            .collect()
    }
    fn draw(&self, game: &Game, s: &Campaign, tick: u32, ui: &mut Ui) {
        self.land(game, s, tick, ui, false);
    }
    fn land(&self, game: &Game, s: &Campaign, tick: u32, ui: &mut Ui, talking: bool) {
        let sky = opengl::perspective(30f32.to_radians(), 4. / 3., 1., 15000.);
        self.art.draw(0, 0, at(0., 0., -10000.), sky, false);
        for start in [-1000., 8000.] {
            let x = (start + 9000. - (tick % 1800) as f32 * 10.).rem_euclid(18000.) - 9000.;
            self.art.draw(1, 0, at(x, 0., -9990.), sky, false);
        }
        let z = &self.layout.camera.zones[self.layout.places[s.place].zone];
        let focus = Vec3::from(z.focus);
        let yaw = z.yaw.to_radians();
        let eye = focus + Vec3::new(yaw.sin(), z.pitch.to_radians().sin(), yaw.cos()) * z.distance;
        let camera = opengl::perspective(35f32.to_radians(), ASPECT, 100., 60000.)
            * view::look_at_mat4(eye, focus, Vec3::Y);
        for &i in &s.places {
            let p = &self.layout.places[i];
            let origin = Affine3A::from_translation(p.position.into());
            if p.is_seen != Some(false) {
                self.art.draw(
                    p.piece,
                    0,
                    origin * Affine3A::from_rotation_y((p.turn * tick as f32).to_radians()),
                    camera,
                    true,
                );
            }
            if p.ring >= 0 && !talking {
                let piece = if i == s.place { p.cursor } else { p.ring };
                self.art
                    .draw(piece as usize, 0, origin * at(0., 10., 0.), camera, true);
            }
        }
        if talking {
            return;
        }
        let waiting = s.waiting(game);
        for &i in &s.places {
            let p = &self.layout.places[i];
            let v = camera.project_point3(p.position.into());
            let x = 480. * (1. + v.x);
            let y = -272. * (1. - v.y);
            let mut marks = 0;
            if let Some((id, place)) = &waiting
                && *place == i
            {
                marks = number(&game.library.events[id].values, "marks");
            }
            for (j, index) in self.missions(game, s, i).into_iter().take(2).enumerate() {
                let m = &game.library.missions[&game.missions[index]];
                let stars = usize::from(number(&m.values, "stars") > 0);
                marks |= number(&m.values, "marks");
                self.art.draw(
                    47,
                    stars,
                    at(x - 16. + 32. * j as f32, y + 18., 0.) * scale(0.5),
                    flat(),
                    false,
                );
            }
            for (j, n) in (0..16).filter(|n| marks & (1 << n) != 0).take(2).enumerate() {
                self.art.draw(
                    46,
                    n,
                    at(x - 16. + 32. * j as f32, y - 20., 0.) * scale(0.5),
                    flat(),
                    false,
                );
            }
            if s.place == i {
                let bob = (tick as f32 * 0.09).sin() * 5.;
                self.art
                    .draw(48, 0, at(x, y + 58. + bob, 0.) * scale(0.6), flat(), false);
            }
        }
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 1., 3000.);
        self.art.draw(49, 0, at(-430., 415., -1900.), projection, false);
        self.art.draw(
            50,
            [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 14][s.place],
            at(-555., 415., -1899.),
            projection,
            false,
        );
        self.art.draw(
            159,
            0,
            at(760., 440., -1900.) * Affine3A::from_rotation_z(-(tick as f32) * 0.006136),
            projection,
            false,
        );
        self.art.draw(160, 0, at(720., 410., -1899.), projection, false);
        for (i, n) in s.energy.to_string().bytes().rev().enumerate() {
            self.art.draw(
                161,
                (n - b'0') as usize,
                at(720. - 50. * i as f32, 355., -1899.),
                projection,
                false,
            );
        }
        ui.rect([0., 497., 960., 47.], DARK);
        let hint = if s.builds_force {
            "D-pad   Move      Cross   Enter      Triangle   Force Edit      Circle   Save and exit"
        } else {
            "D-pad   Move          Cross   Enter          Circle   Save and exit"
        };
        ui.centred(480., 504., 26., hint, WHITE);
    }
    fn title(&self, game: &Game, i: usize, y: f32) -> Result<()> {
        let m = &game.library.missions[&game.missions[i]];
        let place = (number(&m.values, "place") as usize).min(11);
        let mut titles = self.titles.borrow_mut();
        if titles.as_ref().is_none_or(|(p, _)| *p != place) {
            let file = screen::scene(&game.library, &format!("stm{place:02x}_mdl.arz"))?;
            *titles = Some((place, Pieces::new(file, |_| 1)));
        }
        let projection = opengl::perspective(30f32.to_radians(), ASPECT, 1., 3000.);
        self.art.draw(54, 0, at(0., y, -1750.), projection, false);
        self.art.draw(
            55,
            usize::from(number(&m.values, "stars") > 0),
            at(-410., y - 2.5, -1748.),
            projection,
            false,
        );
        titles.as_ref().unwrap().1.draw(
            number(&m.values, "title") as usize,
            0,
            at(20., y, -1749.),
            projection,
            false,
        );
        Ok(())
    }
    fn list(&self, game: &Game, missions: &[usize], row: usize, ui: &mut Ui) -> Result<()> {
        let start = row.saturating_sub(2).min(missions.len().saturating_sub(5));
        ui.overlay([0, 10, 24, 120]);
        for (n, &i) in missions.iter().skip(start).take(5).enumerate() {
            let y = 210. - 100. * n as f32;
            self.title(game, i, y)?;
            let top = 272. - y * 0.58;
            if n + start == row {
                ui.text(128., top - 25., 44., ">", GOLD);
                ui.text(802., top - 25., 44., "<", GOLD);
            } else {
                ui.rect([185., top - 26., 590., 52.], [0, 0, 0, 95]);
            }
        }
        ui.rect([0., 497., 960., 47.], [8, 18, 40, 255]);
        ui.centred(
            480.,
            505.,
            25.,
            "Up / Down   Choose      Left / Right   Page      Cross   Briefing      Circle   Back",
            WHITE,
        );
        Ok(())
    }
    fn briefing(&self, game: &Game, s: &Campaign, index: usize, ui: &mut Ui) -> Result<()> {
        let m = &game.library.missions[&game.missions[index]];
        ui.rect([128., 103., 704., 336.], DARK);
        ui.overlay([0; 4]);
        self.title(game, index, 212.)?;
        ui.rect([0., 497., 960., 47.], [8, 18, 40, 255]);
        ui.centred(
            480.,
            505.,
            25.,
            if s.builds_force {
                "Triangle   Force Edit      L / R   Force      Cross   Fight      Circle   Back"
            } else {
                "Cross   Fight        Circle   Back"
            },
            WHITE,
        );
        let ally: Id = format!("commander_{:02}", s.ally).parse()?;
        let name = if s.ally == 0 {
            "Solo"
        } else {
            game.library.commanders[&ally]
                .name
                .in_languages(["en"])
                .filter(|v| v.is_ascii())
                .unwrap_or(ally.as_str())
        };
        let partner = if s.partners(m).len() > 1 {
            format!("Partner    <   {name}   >")
        } else {
            name.to_owned()
        };
        ui.centred(480., 185., 32., &partner, WHITE);
        let squad = s.squad(m);
        let cost: u32 = squad.iter().map(|&i| s.stock.units[i].cost).sum();
        let force = if s.builds_force {
            format!(
                "L / R     Force {:02}    {}    /    {} ready",
                s.stock.active + 1,
                s.stock.forces[s.stock.active].name,
                squad.len()
            )
        } else {
            "G RED".into()
        };
        ui.centred(480., 245., 30., &force, WHITE);
        ui.centred(
            480.,
            295.,
            28.,
            &format!("GF energy   {cost} / {}", s.budget(m)),
            BLUE,
        );
        ui.centred(
            480.,
            369.,
            29.,
            if squad.is_empty() {
                "Select an affordable force"
            } else {
                "Ready!"
            },
            GOLD,
        );
        Ok(())
    }
    fn words(&self, id: usize, name: &str) -> Result<Vec<TextToken>> {
        let tokens = self
            .messages
            .groups
            .first()
            .and_then(|g| g.get(id))
            .with_context(|| format!("Story message {id}"))?;
        let mut words = Vec::new();
        for &token in tokens {
            if token == TextToken::Variable(0) {
                words.extend(self.messages.write(name));
            } else {
                words.push(token);
            }
        }
        Ok(words)
    }
    fn portrait(&self, seat: usize, figure: usize, actor: Option<&Pieces>, slide: f32) {
        let (x, y, z) = [
            (-255., -125., -975.),
            (-147.5, -139.8, -979.),
            (260., -84.8, -979.),
            (150., -104., -981.),
        ][seat];
        let side = if seat < 2 { -1. } else { 1. };
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 10., 3000.);
        let shift = side * (100. + slide * 300.);
        if let Some(actor) = actor {
            actor.draw([0, 1, 5, 3][seat], 0, at(x + shift, y, z), camera, false);
        } else if seat == 0 {
            self.art.draw(86 + figure, 0, at(x + shift, y, z), camera, false);
        }
    }
    fn illustration(
        &self,
        game: &Game,
        id: i64,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<u32> {
        let settings = &self.pictures;
        let picture = screen::picture(&game.library, &format!("eyecatch{id}.tpl"))?;
        let mut leaving = None;
        let mut frame = 0;
        loop {
            pad.read();
            if pad.pressed & (QUIT | START) != 0 {
                return Ok(pad.pressed);
            }
            if leaving.is_none()
                && (frame >= settings.stay || frame > settings.wait && pad.pressed & (CROSS | CIRCLE) != 0)
            {
                audio.end_voices(settings.leave);
                leaving = Some(frame);
            }
            ui.begin();
            picture();
            ui.overlay([0, 0, 0, settings.opacity(frame, leaving)]);
            ui.finish();
            if leaving.is_some_and(|start| frame >= start + settings.leave) {
                return Ok(0);
            }
            frame += 1;
        }
    }
    fn dialogue(
        &self,
        game: &Game,
        s: &mut Campaign,
        steps: &[StoryStep],
        gifts: &Gifts,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        let mut cast: [Option<(usize, Option<Pieces>)>; 4] = Default::default();
        let mut slide = [0f32; 4];
        let mut speakers = [0usize; 4];
        let mut named = s.battles > 0 && !steps.iter().any(|s| s.act == "ask_name");
        let mut tick = 0u32;
        let mut view = steps.iter().any(|s| s.act == "show");
        let mut skip = false;
        let mut music = None;
        for (index, step) in steps.iter().enumerate() {
            if let Some(items) = gifts.get(&index) {
                if !rewards::show(game, items, pad, ui, audio)? {
                    return Ok(false);
                }
                if let Some(n) = music {
                    audio.music(&game.library, n, 1.);
                }
            }
            let v = &step.values;
            let seat = number(v, "seat") as usize;
            if step.act == "ask_name" {
                audio.end_voices(4);
                if !enter_name(&mut s.name, pad, ui, "Your name") {
                    return Ok(false);
                }
                named = true;
                continue;
            }
            if skip {
                continue;
            }
            match step.act.as_str() {
                "clear_place" => view = false,
                "introduce" if seat < 4 => speakers[seat] = number(v, "figure") as usize,
                "voice" => {
                    let speaker = number(v, "speaker");
                    let clip = number(v, "clip");
                    if !audio.voice(&game.library, speaker, clip) {
                        checkpoint!("Skipped voice {speaker}:{clip}");
                    }
                }
                "picture" => {
                    let b = self.illustration(game, number(v, "picture"), pad, ui, audio)?;
                    if b & QUIT != 0 {
                        return Ok(false);
                    }
                    skip = b & START != 0;
                }
                "scene_music" => {
                    let n = number(v, "music") as u32;
                    music = Some(n);
                    audio.music(&game.library, n, 1.);
                }
                "show" if seat < 4 => {
                    let figure = number(v, "figure") as usize;
                    speakers[seat] = figure;
                    let actor = if seat == 0 {
                        None
                    } else {
                        let upgraded = s.stock.units.iter().any(|u| u.borg.as_str() == "pl0629");
                        let picture = match (upgraded, figure) {
                            (true, 14) => 44,
                            (true, 17) => 45,
                            _ => figure,
                        };
                        let key = format!("stf{picture:02x}_mdl.arz");
                        Some(Pieces::new(screen::scene(&game.library, &key)?, |id| {
                            usize::from(id == [0, 1, 5, 3][seat])
                        }))
                    };
                    if cast[seat].is_none() {
                        slide[seat] = 1.;
                    }
                    cast[seat] = Some((figure, actor));
                }
                "hide" if seat < 4 => cast[seat] = None,
                "say" | "tell" | "join" => {
                    let words = self.words(number(v, "text") as usize, &s.name)?;
                    let speaker = if step.act == "say" {
                        Some(seat)
                    } else {
                        audio.sound(368);
                        None
                    };
                    let name = if named && seat < 4 {
                        self.name(game, s, seat, speakers[seat])
                    } else {
                        Vec::new()
                    };
                    let line = Line::new(self, &words, speaker, &name);
                    let mut age = 0;
                    let mut close = None;
                    loop {
                        pad.read();
                        if pad.pressed & QUIT != 0 {
                            return Ok(false);
                        }
                        if pad.pressed & START != 0 {
                            audio.end_voices(4);
                            skip = true;
                            break;
                        }
                        if close.is_none() && pad.pressed & (CROSS | CIRCLE) != 0 {
                            if age >= line.complete {
                                close = Some(age);
                            } else {
                                age = line.complete;
                            }
                        }
                        if close.is_some_and(|start| age >= start + line.exit) {
                            break;
                        }
                        ui.begin();
                        self.land(game, s, tick, ui, true);
                        ui.overlay([0, 0, 15, 62]);
                        self.backdrop(s, tick, view, cast[0].is_some());
                        for i in [3, 1, 2, 0] {
                            if let Some((n, actor)) = &cast[i] {
                                slide[i] = (slide[i] - 1. / 16.).max(0.);
                                self.portrait(i, *n, actor.as_ref(), slide[i]);
                            }
                        }
                        line.draw(self, age, close);
                        ui.finish();
                        age += 1;
                        tick = tick.wrapping_add(1);
                    }
                }
                _ => {}
            }
        }
        audio.end_voices(6);
        Ok(true)
    }
}

pub(super) fn enter_name(name: &mut String, pad: &mut Pad, ui: &mut Ui, title: &str) -> bool {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 -";
    let mut draft = name.clone();
    let mut cursor = 0;
    let mut repeat = Repeat::default();
    loop {
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return false;
        }
        if b & CIRCLE != 0 {
            return true;
        }
        if b & START != 0 && !draft.trim().is_empty() {
            *name = draft;
            return true;
        }
        if b & SQUARE != 0 {
            draft.pop();
        }
        if b & CROSS != 0 && draft.len() < 12 {
            draft.push(alphabet[cursor] as char);
        }
        let step = i32::from(b & RIGHT != 0) - i32::from(b & LEFT != 0)
            + 8 * (i32::from(b & DOWN != 0) - i32::from(b & UP != 0));
        cursor = wrap(cursor, step, alphabet.len());
        ui.begin();
        ui.centred(480., 18., 34., title, BLUE);
        ui.centred(480., 65., 40., &draft, GOLD);
        for (i, &ch) in alphabet.iter().enumerate() {
            let x = 284. + (i % 8) as f32 * 56.;
            let y = 127. + (i / 8) as f32 * 43.;
            if i == cursor {
                ui.rect([x - 25., y, 50., 40.], [205, 75, 20, 255]);
            }
            ui.centred(x, y + 1., 32., &(ch as char).to_string(), WHITE);
        }
        ui.centred(
            480.,
            488.,
            26.,
            "Cross   Type       Square   Erase       Start   Accept       Circle   Cancel",
            WHITE,
        );
        ui.finish();
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_pages(game: &Game, ui: &mut Ui) -> Result<()> {
    let map = Map::load(game)?;
    for n in 0..5 {
        let picture = screen::picture(&game.library, &format!("eyecatch{n}.tpl"))?;
        ui.begin();
        picture();
        screenshot(ui, &format!("illustration-{n}.ppm"))?;
        ui.finish();
    }
    let mut s = Campaign::new(game, 5)?;
    let actor = Pieces::new(screen::scene(&game.library, "stf11_mdl.arz")?, |i| {
        usize::from(i == 5)
    });
    for i in 0..3 {
        let id = &game.missions[i];
        s.place = number(&game.library.missions[id].values, "place") as usize;
        s.steps(game, &game.library.missions[id].before)?;
        ui.begin();
        map.land(game, &s, 45, ui, i == 0);
        if i == 0 {
            ui.overlay([0, 0, 15, 62]);
            map.backdrop(&s, 45, false, true);
            map.portrait(2, 17, Some(&actor), 0.);
            map.portrait(0, 0, None, 0.);
            Line::new(&map, &map.words(0, &s.name)?, Some(0), &[]).draw(&map, 150, None);
        }
        screenshot(ui, &format!("story-{i}.ppm"))?;
        ui.finish();
        if i == 2 {
            map.samples(game, &s, ui)?;
            ui.begin();
            map.draw(game, &s, 46, ui);
            map.list(game, &map.missions(game, &s, s.place), 0, ui)?;
            screenshot(ui, "story-list.ppm")?;
            ui.finish();
            ui.begin();
            map.draw(game, &s, 46, ui);
            map.briefing(game, &s, i, ui)?;
            screenshot(ui, "story-brief.ppm")?;
            ui.finish();
        }
        s.finish(game, id, true, &[0], &[])?;
        while let Some(id) = s.immediate(game) {
            s.event(game, &id)?;
        }
    }
    drop(map);
    garage::capture_page(game, ui, "garage")
}

// Send actual button edges through both destination screens, then take
// the resulting mission through the simulation and back to the map.
#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut session = Session::open(game)?;
    let mut press = |buttons: &[u32], force: bool| -> Result<Action> {
        let mut pad = Pad {
            script: Some(buttons.iter().flat_map(|&b| [0, b]).collect()),
            ..Default::default()
        };
        session.run(game, &mut pad, ui, audio, force)
    };
    ensure!(
        matches!(
            press(&[RIGHT, CROSS, TRIANGLE, CROSS, DOWN, CROSS, CIRCLE], true)?,
            Action::Back
        ),
        "Garage return"
    );
    ensure!(
        matches!(press(&[CROSS, START, CROSS], false)?, Action::Fight(0)),
        "New game"
    );
    ensure!(session.campaign.stock.slots() == [1, 0], "Force before Story");
    ensure!(session.take_battle() == Some(0), "Missing handoff");
    let mut scene = game.deploy(session.campaign.plan(game, &game.missions[0])?, 284857219, true)?;
    ending::preview(&mut scene)?;
    let won = scene.battle.outcome() == Some(BattleOutcome::Won(0));
    session.finish(game, 0, &scene, won)?;
    drop(scene);
    ensure!(
        session.campaign.battles == 1 && session.campaign.stock.units[0].experience > 0,
        "Battle not credited"
    );
    let mut pad = Pad {
        script: Some([0, START, 0, START, 0, CIRCLE, 0, CIRCLE, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(
        matches!(session.run(game, &mut pad, ui, audio, false)?, Action::Back),
        "Map return"
    );
    checkpoint!(
        "Story round trip: won={won}, energy={}, saved force={:?}",
        session.campaign.energy,
        session.campaign.stock.slots()
    );
    Ok(())
}
