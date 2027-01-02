use super::*;
use crate::{
    campaign::{Awards, Campaign, Gifts, Store, number},
    render::screen::{self, Pieces},
};
use capsule_content::{asset::AssetReference, definition::campaign::StoryStep};
use capsule_model::text::{TextFile, TextToken};
use serde::Deserialize;
mod briefing;
pub(super) mod choice;
mod conversation;
mod map;
mod players;
pub(super) mod prologue;
pub(super) mod records;
pub(super) mod start;
use briefing::Briefing;
pub(super) use map::eased;
use map::{Flight, Layout, Visit};
pub(super) mod rewards;
use conversation::{Line, Settings, WIDTHS};

pub(super) enum Action {
    Opening,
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
    pub(super) fn edit_versus(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        force: Option<usize>,
        limit: u32,
        panel: choice::Panel,
    ) -> Result<Option<(choice::Panel, usize)>> {
        let previous = self.campaign.stock.active;
        self.campaign.stock.active = force.unwrap_or(previous);
        let result = garage::from_selector(
            game,
            pad,
            ui,
            audio,
            &mut self.campaign,
            limit,
            panel.into_icons(),
        );
        let edited = std::mem::replace(&mut self.campaign.stock.active, previous);
        let Some(icons) = result? else { return Ok(None) };
        self.store.write(game, &self.campaign)?;
        let panel = choice::Panel::load(
            game,
            &self.campaign.stock,
            Some(Alternative::Random),
            ui,
            Some(icons),
        )?;
        Ok(Some((panel, edited)))
    }

    pub(super) fn guest(game: &Game) -> Result<Self> {
        Ok(Self {
            store: Store::temporary(),
            campaign: Campaign::new(game, micros() as u32)?,
            battle: None,
            resume: false,
            after: None,
        })
    }
    pub(super) fn saved(game: &Game, player: usize) -> Result<Self> {
        let (store, saved) = Store::player(game, player)?;
        Ok(Self {
            store,
            campaign: saved.context("Missing player file")?,
            battle: None,
            resume: false,
            after: None,
        })
    }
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
    pub(super) fn collection(&self) -> Option<&crate::campaign::Stock> {
        self.store.has_save().then_some(&self.campaign.stock)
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
        if !next.replaying() {
            next.records.battle(game, scene, won);
        }
        next.stock.seen.extend(scene.seen.iter().cloned());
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
        let action = std::thread::scope(|scope| {
            // Decoding the map does not depend on a save or a mission.
            // Overlap the start menu or post-battle awards. Only the
            // display thread uploads the pending textures and buffers.
            let pending = if !force && self.campaign.begun {
                std::thread::Builder::new()
                    .stack_size(4 << 20)
                    .spawn_scoped(scope, || Map::prepare(game))
                    .ok()
            } else {
                None
            };
            self.navigate(game, pad, ui, audio, force, || {
                let start = micros();
                let mut map = match pending {
                    Some(load) => load
                        .join()
                        .map_err(|_| anyhow::anyhow!("Story map loader failed"))??,
                    None => Map::prepare(game)?,
                };
                map.art.upload();
                checkpoint!("Story map ready: {} us at handoff", micros() - start);
                Ok(map)
            })
        });
        if !matches!(action, Ok(Action::Fight(_))) {
            self.campaign.end_replay();
        }
        action
    }
    fn navigate(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        force: bool,
        load_map: impl FnOnce() -> Result<Map>,
    ) -> Result<Action> {
        // Resolve any interrupted result before starting a new run or
        // loading the town. The garage and town each have large scenes.
        let rewarding = self.after.is_some().then_some(ui.frames);
        if let Some((_, _, awards)) = self.after.as_mut() {
            if !rewards::show(game, &awards.drops, pad, ui, audio)? {
                return Ok(Action::Quit);
            }
            awards.drops.clear();
        }
        if !start::full::resolve(game, &mut self.campaign, &mut self.store, pad, ui, audio)? {
            return Ok(Action::Quit);
        }
        if let Some(start) = rewarding
            && !self.campaign.replaying()
        {
            self.campaign.records.ticks = self
                .campaign
                .records
                .ticks
                .saturating_add(ui.frames.wrapping_sub(start));
        }
        if force {
            let tools = options::Options::load().tools;
            if !garage::standalone(game, pad, ui, audio, &mut self.campaign, tools)? {
                return Ok(Action::Quit);
            }
            self.store.write(game, &self.campaign)?;
            return Ok(Action::Back);
        }
        let mut first = false;
        if !std::mem::take(&mut self.resume) {
            use start::Start;
            let next = match start::choose(game, &self.campaign, pad, ui, audio)? {
                Start::Quit => return Ok(Action::Quit),
                Start::Back => return Ok(Action::Back),
                Start::MissionTest => return Ok(Action::Replay),
                Start::Begin(level) => Some(self.campaign.restart(game, level)?),
                Start::Replay(level) => {
                    self.campaign.start_replay(game, level)?;
                    None
                }
                Start::Continue => {
                    if let Some(id) = &self.campaign.pending_ending {
                        let index = game
                            .missions
                            .iter()
                            .position(|m| m == id)
                            .context("Ending mission")?;
                        self.after = Some((
                            index,
                            true,
                            Awards {
                                drops: vec![],
                                gifts: Default::default(),
                            },
                        ));
                        None
                    } else if self.campaign.over {
                        Some(self.campaign.next_round(game)?)
                    } else {
                        None
                    }
                }
            };
            if let Some(mut campaign) = next {
                // Until the movie and prologue finish the previous save is intact.
                let start = ui.frames;
                if !prologue::show(game, pad, ui, audio)? {
                    return Ok(Action::Quit);
                }
                campaign.records.ticks = ui.frames - start;
                campaign.begun = true;
                self.store.write(game, &campaign)?;
                self.campaign = campaign;
                self.after = None;
                first = true;
            }
        }
        blackout(ui);
        let mut map = load_map()?;
        let s = &mut self.campaign;
        let initial = self.after.as_ref().map(|a| a.0).or_else(|| first.then_some(0));
        map.start(game, s, initial);
        // USA map entry (8017BE78) waits for the map assets and opens
        // from black over 32 ticks. Keep the first event and save clock
        // behind this gate, including when returning from a battle.
        for tick in 1..=32 {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(Action::Quit);
            }
            ui.begin();
            map.draw(game, s, map.flight.count, ui);
            ui.veil([0, 0, 0, ((32 - tick) * 255 / 32) as u8]);
            ui.finish();
        }
        pad.consume_held();
        // Count presented Story frames and simulation ticks separately, so
        // loading, the title desk and time away from the game are excluded.
        let mut since = ui.frames;
        let mut save = |store: &mut Store, s: &mut Campaign, ui: &Ui| {
            if !s.replaying() {
                s.records.ticks = s.records.ticks.saturating_add(ui.frames.wrapping_sub(since));
            }
            since = ui.frames;
            store.write(game, s)
        };
        let mut input = Repeat::default();
        let mut selected = first.then_some(Visit::Active);
        if let Some((index, won, awards)) = self.after.take() {
            let mission = &game.library.missions[&game.missions[index]];
            if !s.replaying()
                && !map.dialogue(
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
                )?
            {
                return Ok(Action::Quit);
            }
            save(&mut self.store, s, ui)?;
            if s.over && !s.replaying() {
                let fade = map.pictures.ending;
                audio.fade_ticks(fade);
                for t in 1..=fade {
                    pad.read();
                    if pad.pressed & QUIT != 0 {
                        return Ok(Action::Quit);
                    }
                    ui.begin();
                    map.land(game, s, map.flight.count, ui, true);
                    ui.veil([0, 0, 0, (255 * t / fade) as u8]);
                    ui.finish();
                }
                drop(map);
                match film::ending(game, pad, ui, audio) {
                    Ok(false) => return Ok(Action::Quit),
                    Ok(true) => (),
                    Err(e) => {
                        checkpoint!("Ending movie skipped: {e:#}");
                        audio.fade();
                    }
                }
                let result = records::show(game, s, pad, ui, audio)?;
                if matches!(result, Action::Opening) {
                    let pending = s.pending_ending.take();
                    if let Err(e) = self.store.write(game, s) {
                        s.pending_ending = pending;
                        return Err(e);
                    }
                }
                return Ok(result);
            }
            if !map.travel(game, s, false, None, pad, ui) {
                return Ok(Action::Quit);
            }
        }
        let mut heard = None;
        loop {
            if let Some(id) = s.immediate(game) {
                let gifts = s.event(game, &id)?;
                if !map.dialogue(game, s, &game.library.events[&id].steps, &gifts, pad, ui, audio)? {
                    return Ok(Action::Quit);
                }
                save(&mut self.store, s, ui)?;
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
                    Fade::Black(32).leave(ui, |ui, _| map.draw_visit(game, s, &missions, selected, ui))?;
                    save(&mut self.store, s, ui)?;
                    return Ok(Action::Back);
                }
                first = false;
                audio.sound(123);
                if !map.travel(game, s, false, None, pad, ui) {
                    return Ok(Action::Quit);
                }
            } else if b & TRIANGLE != 0 && s.builds_force {
                Fade::Black(32).towards(ui, game, Some(Destination::Editor), |ui, _| {
                    map.draw_visit(game, s, &missions, selected, ui)
                })?;
                if !garage::edit(game, pad, ui, audio, s)? {
                    return Ok(Action::Quit);
                }
                save(&mut self.store, s, ui)?;
                Fade::Black(32).enter(ui, |ui, _| map.draw_visit(game, s, &missions, selected, ui))?;
                heard = None;
            } else if let Some(visit) = selected {
                if let Visit::Choose(mut list) = visit
                    && b & (UP | DOWN | LEFT | RIGHT) != 0
                    && !missions.is_empty()
                {
                    if list.change(b, missions.len()) {
                        selected = Some(Visit::Choose(list));
                        map.flight.arena = Some(arena(game, missions[list.row]));
                        audio.sound(119);
                    }
                } else if first || b & (CROSS | START) != 0 {
                    if !first && visit.needs_choice(missions.len()) {
                        audio.sound(122);
                        selected = Some(Visit::Choose(map::List::default()));
                        if !map.slide_list(game, s, &missions, pad, ui)? {
                            return Ok(Action::Quit);
                        }
                        continue;
                    }
                    let row = match visit {
                        Visit::Active => 0,
                        Visit::Choose(list) => list.row,
                    };
                    let Some(&index) = missions.get(row) else {
                        selected = None;
                        continue;
                    };
                    let id = &game.missions[index];
                    let m = &game.library.missions[id];
                    let Some(art) = prepare_during(
                        || briefing::Artwork::prepare(game, index),
                        || {
                            if !first {
                                audio.sound(122);
                                if let Visit::Choose(list) = visit
                                    && !map.raise(game, s, &missions, list, true, pad, ui)?
                                {
                                    return Ok(false);
                                }
                            }
                            if s.replaying() {
                                return Ok(true);
                            }
                            let gifts = s.steps(game, &m.before)?;
                            map.dialogue(game, s, &m.before, &gifts, pad, ui, audio)
                        },
                    )?
                    else {
                        return Ok(Action::Quit);
                    };
                    first = false;
                    let partners = s.partners(m);
                    let mut partner = partners.iter().position(|&n| n == s.ally).unwrap_or(0);
                    let mut panel = Briefing::assemble(game, s, index, &partners, art)?;
                    let mut repeat = Repeat::default();
                    loop {
                        pad.read();
                        let b = pad.pressed | repeat.read(pad);
                        if b & QUIT != 0 {
                            return Ok(Action::Quit);
                        }
                        if b & CIRCLE != 0 {
                            audio.sound(123);
                            if panel.cancel() {
                                continue;
                            }
                            if let Visit::Choose(list) = visit
                                && !map.raise(game, s, &missions, list, false, pad, ui)?
                            {
                                return Ok(Action::Quit);
                            }
                            heard = None;
                            break;
                        }
                        if panel.choosing && b & (LEFT | RIGHT) != 0 {
                            partner = wrap(partner, if b & RIGHT != 0 { 1 } else { -1 }, partners.len());
                            audio.sound(119);
                        }
                        if partners[partner] != 0 || panel.free {
                            s.ally = partners[partner];
                        }
                        if s.builds_force {
                            if b & TRIANGLE != 0 {
                                Fade::Black(32).towards(ui, game, Some(Destination::Editor), |ui, _| {
                                    panel.draw(&map, game, s, ui)
                                })?;
                                if !garage::edit_with_limit(game, pad, ui, audio, s, s.budget(m))? {
                                    return Ok(Action::Quit);
                                }
                                save(&mut self.store, s, ui)?;
                                audio.music(&game.library, s.music, 1.);
                                Fade::Black(32).enter(ui, |ui, _| panel.draw(&map, game, s, ui))?;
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
                            if !panel.open() {
                                audio.sound(122);
                            } else if !s.builds_force && s.squad(m).is_empty() {
                                audio.sound(125);
                                continue;
                            } else {
                                if panel.choosing && s.ally != 0 {
                                    let clips = &map.voices[s.ally];
                                    let clip = clips[(map.flight.count as usize) % clips.len()];
                                    audio.voice(&game.library, s.ally as i64, clip);
                                    for _ in 0..60 {
                                        pad.read();
                                        if pad.pressed & QUIT != 0 {
                                            return Ok(Action::Quit);
                                        }
                                        if pad.pressed & START != 0 {
                                            break;
                                        }
                                        map.step(s, pad);
                                        ui.begin();
                                        panel.draw(&map, game, s, ui)?;
                                        ui.finish();
                                    }
                                }
                                if s.builds_force {
                                    Fade::Black(32).towards(
                                        ui,
                                        game,
                                        Some(Destination::Selector),
                                        |ui, _| panel.draw(&map, game, s, ui),
                                    )?;
                                    match choice::choose(
                                        game,
                                        pad,
                                        ui,
                                        audio,
                                        s,
                                        &mut self.store,
                                        s.budget(m),
                                    )? {
                                        choice::Next::Quit => return Ok(Action::Quit),
                                        choice::Next::Back => {
                                            audio.music(&game.library, s.music, 1.);
                                            Fade::Black(32)
                                                .enter(ui, |ui, _| panel.draw(&map, game, s, ui))?;
                                            continue;
                                        }
                                        choice::Next::Fight(_) => (),
                                    }
                                } else {
                                    audio.fade();
                                    for tick in 1..=32 {
                                        pad.read();
                                        if pad.pressed & QUIT != 0 {
                                            return Ok(Action::Quit);
                                        }
                                        ui.begin();
                                        panel.draw(&map, game, s, ui)?;
                                        ui.veil([0, 0, 0, (tick * 255 / 32) as u8]);
                                        ui.finish();
                                    }
                                }
                                save(&mut self.store, s, ui)?;
                                self.battle = Some(index);
                                self.resume = true;
                                audio.sound(124);
                                return Ok(Action::Fight(index));
                            }
                        }
                        ui.begin();
                        map.step(s, pad);
                        panel.draw(&map, game, s, ui)?;
                        ui.finish();
                    }
                }
            } else if b & START != 0 {
                match map.pause(game, s, pad, ui, audio) {
                    map::Answer::Quit => return Ok(Action::Quit),
                    map::Answer::Back => (),
                    answer => {
                        save(&mut self.store, s, ui)?;
                        if answer == map::Answer::Leave {
                            Fade::Black(32).leave(ui, |ui, _| {
                                map.draw_pause(game, s, ui, 32, 2, None);
                                Ok(())
                            })?;
                            return Ok(Action::Back);
                        }
                    }
                }
            } else if b & CROSS != 0 {
                if let Some((id, place)) = s.waiting(game)
                    && place == s.place
                {
                    s.home = s.place;
                    audio.sound(122);
                    if !map.travel(game, s, true, missions.first().copied(), pad, ui) {
                        return Ok(Action::Quit);
                    }
                    let gifts = s.event(game, &id)?;
                    if !map.dialogue(game, s, &game.library.events[&id].steps, &gifts, pad, ui, audio)? {
                        return Ok(Action::Quit);
                    }
                    save(&mut self.store, s, ui)?;
                    if !map.travel(game, s, false, None, pad, ui) {
                        return Ok(Action::Quit);
                    }
                    heard = None;
                    continue;
                }
                if missions.is_empty() {
                    audio.sound(125)
                } else {
                    s.home = s.place;
                    selected = Some(Visit::enter(s.replaying()));
                    audio.sound(122);
                    let mut travel =
                        |map: &mut Map| Ok(map.travel(game, s, true, missions.first().copied(), pad, ui));
                    let entered = if s.replaying() || missions.len() > 1 {
                        map.enter_list(game, missions[0], travel)?
                    } else {
                        travel(&mut map)?
                    };
                    if !entered || (s.replaying() && !map.slide_list(game, s, &missions, pad, ui)?) {
                        return Ok(Action::Quit);
                    }
                }
            } else if let Some(direction) = [DOWN, UP, RIGHT, LEFT].iter().position(|mask| b & mask != 0)
                && s.travel(game, direction)?
            {
                audio.sound(119);
            }
            ui.begin();
            map.step(s, pad);
            map.draw_visit(game, s, &missions, selected, ui)?;
            ui.finish();
        }
    }
}

// CPU work only. Join the scoped worker even when the player leaves.
// If the thread or its stack isn't available, load after the animation.
fn prepare_during<T: Send>(
    load: impl Fn() -> Result<T> + Sync,
    show: impl FnOnce() -> Result<bool>,
) -> Result<Option<T>> {
    std::thread::scope(|scope| {
        #[cfg(target_os = "vita")]
        let overlap = crate::diagnostics::heap_mb() >= 80;
        #[cfg(not(target_os = "vita"))]
        let overlap = true;
        let pending = if overlap {
            std::thread::Builder::new()
                .stack_size(2 << 20)
                .spawn_scoped(scope, &load)
                .ok()
        } else {
            None
        };
        let shown = show();
        let ready = pending.map(|job| job.join());
        if !shown? {
            return Ok(None);
        }
        let data = match ready {
            Some(result) => result.map_err(|_| anyhow::anyhow!("Story artwork loader failed"))??,
            None => load()?,
        };
        Ok(Some(data))
    })
}

fn arena(game: &Game, index: usize) -> i64 {
    number(&game.library.missions[&game.missions[index]].values, "arena")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_during_artwork_preparation_discards_the_result() -> Result<()> {
        use std::sync::atomic::{AtomicBool, Ordering};
        let finished = AtomicBool::new(false);
        let load = || {
            finished.store(true, Ordering::Release);
            Ok(42)
        };
        assert_eq!(prepare_during(load, || Ok(false))?, None);
        assert!(finished.load(Ordering::Acquire));
        assert_eq!(prepare_during(load, || Ok(true))?, Some(42));
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_pages_retain_the_title_of_every_mission() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut checked = 0;
        for place in 0..=11 {
            let name = format!("stm{place:02x}_mdl.arz");
            let full = screen::scene(&game.library, &name)?;
            let page = Map::prepare_titles(&game, place)?;
            for (i, id) in game.missions.iter().enumerate() {
                if Map::title_page(&game, i) == place {
                    let n = number(&game.library.missions[id].values, "title") as usize;
                    assert!(
                        full.picture_of(n).is_some() && page.radius(n) > 0.,
                        "{id} title {name}:{n}"
                    );
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, game.missions.len());
        Ok(())
    }
}
#[derive(Deserialize)]
struct Pictures {
    ending: u32,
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
struct Map {
    panel: briefing::Settings,
    icons: briefing::Icons,
    voices: Vec<Vec<i64>>,
    flight: Flight,
    star_motion: Vec<Affine3A>,
    mark_motion: Vec<Affine3A>,
    board_motion: Vec<Affine3A>,
    pause_motion: Vec<Affine3A>,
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
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    fn load(game: &Game) -> Result<Self> {
        let mut map = Self::prepare(game)?;
        map.art.upload();
        Ok(map)
    }

    fn prepare(game: &Game) -> Result<Self> {
        let settings: toml::Table = toml::from_str(include_str!(
            "../../../../../content/definitions/screens/campaign.toml"
        ))?;
        let layout = Layout::load(game, &settings)?;
        let mut by_place = vec![Vec::new(); layout.places.len()];
        for (i, id) in game.missions.iter().enumerate() {
            let place = number(&game.library.missions[id].values, "place") as usize;
            by_place.get_mut(place).context("Mission outside map")?.push(i);
        }
        let scene = screen::menu_scene(&game.library, "story00_mdl.arc", 165, Self::samples_for_piece)?;
        // Baking local vertices removes the root. The panel and the map
        // signs explicitly keep its animated rotation and scale.
        let motion = |id: usize, frames: usize| -> Vec<Affine3A> {
            let piece = &scene.pieces[id];
            (0..frames)
                .map(|n| {
                    piece
                        .pose(&capsule_model::scene::PieceMoment {
                            animation: piece.animations.first().map(|a| (a, n as f32)),
                            translation: Some(Vec3::ZERO),
                            ..Default::default()
                        })
                        .joints[0]
                })
                .collect()
        };
        let star_motion = motion(47, 51);
        let mark_motion = motion(46, 61);
        let board_motion = motion(58, 21);
        let pause_motion = motion(101, 21);
        let art = Pieces::sampled(scene, Self::samples_for_piece, |i, n| match i {
            // The board is folded to zero at frame zero. Bake its
            // open surface and apply the animated root when drawing.
            58 | 101 => [20., 0., 0.],
            16..=30 => [0., (n * 4) as f32, 0.],
            107 => [0., n as f32 / 16., 0.],
            95 | 96 => [0., (n / WIDTHS) as f32, (n % WIDTHS) as f32 * 0.5],
            _ => [n as f32; 3],
        });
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
            panel: settings["values"]["panel"].clone().try_into()?,
            icons: settings["values"]["partners"]["icons"].clone().try_into()?,
            voices: settings["values"]["voices"].clone().try_into()?,
            flight: Flight::new(&layout, 10, None, false),
            star_motion,
            mark_motion,
            board_motion,
            pause_motion,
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
    fn samples_for_piece(i: usize) -> usize {
        match i {
            2..=7 | 9..=13 | 15 => 12,
            31..=45 => 7,
            16..=30 => 15,
            107 => 16,
            0
            | 1
            | 8
            | 14
            | 48
            | 49
            | 54
            | 58..=60
            | 64
            | 65
            | 67..=69
            | 71
            | 72
            | 74..=83
            | 86..=88
            | 101..=103
            | 108
            | 110..=140
            | 157..=160
            | 162
            | 163
            | 165 => 1,
            70 => 14,
            73 | 84 | 85 | 104..=106 => 3,
            95 | 96 => WIDTHS * 2,
            97 => 2,
            46 => 16,
            47 | 55 => 2,
            50 => 17,
            109 => 9,
            161 => 10,
            _ => 0,
        }
    }
    fn missions(&self, game: &Game, s: &Campaign, place: usize) -> Vec<usize> {
        self.by_place[place]
            .iter()
            .copied()
            .filter(|&i| s.available(&game.missions[i]))
            .collect()
    }
    fn start(&mut self, game: &Game, s: &Campaign, mission: Option<usize>) {
        self.flight = Flight::new(
            &self.layout,
            s.place,
            mission.map(|i| arena(game, i)),
            mission.is_some(),
        );
    }
    fn step(&mut self, s: &Campaign, pad: &Pad) {
        self.flight.step(&self.layout, s.place, pad.look);
    }
    fn travel(
        &mut self,
        game: &Game,
        s: &Campaign,
        entering: bool,
        mission: Option<usize>,
        pad: &mut Pad,
        ui: &mut Ui,
    ) -> bool {
        self.flight.begin(entering, mission.map(|i| arena(game, i)));
        for _ in 0..self.layout.ticks {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return false;
            }
            self.step(s, pad);
            ui.begin();
            self.draw(game, s, self.flight.count, ui);
            ui.finish();
        }
        true
    }
    fn slide_list(
        &mut self,
        game: &Game,
        s: &Campaign,
        missions: &[usize],
        pad: &mut Pad,
        ui: &mut Ui,
    ) -> Result<bool> {
        for t in 1..=16 {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            self.step(s, pad);
            ui.begin();
            self.draw(game, s, self.flight.count, ui);
            self.list_at(game, missions, map::List::default(), ui, eased(t, 16), 0.)?;
            ui.finish();
        }
        Ok(true)
    }
    fn draw(&self, game: &Game, s: &Campaign, tick: u32, ui: &mut Ui) {
        self.land(game, s, tick, ui, false);
    }
    fn draw_visit(
        &self,
        game: &Game,
        s: &Campaign,
        missions: &[usize],
        visit: Option<Visit>,
        ui: &mut Ui,
    ) -> Result<()> {
        self.draw(game, s, self.flight.count, ui);
        if let Some(Visit::Choose(list)) = visit {
            self.list_at(game, missions, list, ui, 1., 0.)?;
        }
        Ok(())
    }
    fn land(&self, game: &Game, s: &Campaign, tick: u32, ui: &mut Ui, talking: bool) {
        let sky = opengl::perspective(30f32.to_radians(), 4. / 3., 1., 15000.);
        self.art.draw(0, 0, at(0., 0., -10000.), sky, false);
        for start in [-1000., 8000.] {
            let x = (start + 9000. - (tick % 1800) as f32 * 10.).rem_euclid(18000.) - 9000.;
            self.art.draw(1, 0, at(x, 0., -9990.), sky, false);
        }
        let camera = self.flight.matrix(&self.layout);
        let depth = self.flight.depth;
        let outside = 1. - depth;
        let pulse = usize::from((tick as f32 * self.layout.pulse).sin() > 0.);
        let covered = |i| s.looks.get(&i) == Some(&6);
        if s.places.iter().any(|&i| covered(i)) {
            for &i in &s.places {
                let p = &self.layout.places[i];
                if !covered(i) || p.is_seen == Some(false) {
                    continue;
                }
                let Some(position) = self.layout.position(s.place, i, depth) else {
                    continue;
                };
                let place = Affine3A::from_translation(position);
                for skip in [&[1, 2][..], &[0, 1, 3][..]] {
                    self.art.draw_except(p.piece, pulse, place, camera, true, skip);
                }
            }
            let (place, key) = self.flight.shadow();
            self.art.shadow(107, key, place, camera);
        }
        for &i in &s.places {
            let p = &self.layout.places[i];
            let Some(pos) = self.layout.position(s.place, i, depth) else {
                continue;
            };
            let origin = Affine3A::from_translation(pos);
            if p.is_seen != Some(false) {
                let dress = s.looks.get(&i).copied().unwrap_or_default();
                let look = if p.piece == 14 {
                    0
                } else {
                    self.layout.looks.get(dress).copied().unwrap_or(0.) as usize + pulse
                };
                let place = origin * Affine3A::from_rotation_y((p.turn * tick as f32).to_radians());
                self.art.draw_except(
                    p.piece,
                    look,
                    place,
                    camera,
                    true,
                    if covered(i) { &[0, 2, 3] } else { &[] },
                );
            }
            if p.ring >= 0 && !talking && (outside > 0. || i == s.place) {
                let place = origin * at(0., self.layout.ring_height, 0.);
                if i == s.place || i == s.home {
                    let colour = if i == s.place {
                        [0.8, 0., 0., 1.]
                    } else {
                        [0.847, 0.847, 0.847, outside]
                    };
                    self.art.paint(
                        p.cursor as usize,
                        ((tick % 60) / 4) as usize,
                        place,
                        camera,
                        true,
                        colour,
                    );
                } else {
                    let dress = s.looks.get(&i).copied().unwrap_or(0);
                    let key = self.layout.ring_looks.get(dress).copied().unwrap_or(0.) as usize;
                    self.art.paint(
                        p.ring as usize,
                        key,
                        place,
                        camera,
                        true,
                        [1., 1., 1., 0.6 * outside],
                    );
                }
            }
        }
        if talking {
            return;
        }
        let waiting = s.waiting(game);
        for &i in &s.places {
            let p = &self.layout.places[i];
            let Some(pos) = self.layout.position(s.place, i, depth) else {
                continue;
            };
            let v = camera.project_point3(pos);
            if v.z > 1. || v.x.abs() > 1.2 || v.y.abs() > 1.25 {
                continue;
            }
            let x = 480. * (1. + v.x);
            let y = -272. * (1. - v.y);
            let mut marks = 0;
            if let Some((id, place)) = &waiting
                && *place == i
            {
                marks = number(&game.library.events[id].values, "marks");
            }
            let missions = self.missions(game, s, i);
            if !s.replaying()
                && outside > 0.
                && missions
                    .iter()
                    .any(|&id| self.layout.chaos.arenas.contains(&arena(game, id)))
            {
                let place = self.flight.billboard(pos + Vec3::from(p.chaos))
                    * Affine3A::from_rotation_x(-std::f32::consts::FRAC_PI_2)
                    * Affine3A::from_rotation_y((tick as f32 * self.layout.chaos.turn).to_radians());
                self.art.draw(self.layout.chaos.piece, 0, place, camera, true);
            }
            if !p.has_signs && i != s.place {
                continue;
            }
            for (j, index) in missions.into_iter().take(2).enumerate() {
                let m = &game.library.missions[&game.missions[index]];
                let stars = usize::from(number(&m.values, "stars") > 0);
                if !s.replaying() {
                    marks |= number(&m.values, "marks");
                }
                self.art.draw(
                    47,
                    stars,
                    at(x - 16. + 32. * j as f32, y + 18., 0.)
                        * scale(0.45)
                        * self.star_motion[(tick % 51) as usize],
                    flat(),
                    false,
                );
            }
            for (j, n) in (0..16).filter(|n| marks & (1 << n) != 0).take(2).enumerate() {
                self.art.draw(
                    46,
                    n,
                    at(
                        x - 16. + 32. * j as f32,
                        y - 20. + 2. * (tick as f32 * std::f32::consts::TAU / 61.).sin(),
                        0.,
                    ) * scale(0.45)
                        * self.mark_motion[(tick % 61) as usize],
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
        let name = if self.flight.inside {
            self.flight.arena.and_then(|n| {
                [0, 1, 2, 3, 4, 5, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15]
                    .get(n as usize)
                    .copied()
            })
        } else {
            None
        };
        self.art.draw(
            50,
            name.unwrap_or([0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 14][s.place]),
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
        if s.clears() > 0 {
            self.art.draw(108, 0, at(745., -385., -1900.), projection, false);
            self.art
                .draw(110, 0, at(770., -377.65, -1899.), projection, false);
            self.art.draw(
                109,
                (s.level + 1) as usize,
                at(662.5, -370., -1899.),
                projection,
                false,
            );
        }
        ui.rect([0., 497., 960., 47.], DARK);
        let hint = if self.flight.inside {
            "Right stick   View       Cross   Briefing       Circle   Back"
        } else if s.builds_force {
            "D-pad   Move    Cross   Enter    Triangle   Force Edit    Start   Menu    Circle   Save and exit"
        } else {
            "D-pad   Move       Cross   Enter       Start   Menu       Circle   Save and exit"
        };
        ui.centred(480., 505., 24., hint, WHITE);
    }
    fn title_page(game: &Game, i: usize) -> usize {
        (number(&game.library.missions[&game.missions[i]].values, "place") as usize).min(11)
    }
    fn prepare_titles(game: &Game, place: usize) -> Result<Pieces> {
        let ids = game
            .missions
            .iter()
            .enumerate()
            .filter(|(i, _)| Self::title_page(game, *i) == place)
            .map(|(_, id)| number(&game.library.missions[id].values, "title") as usize)
            .collect();
        let file = screen::selected_scene(&game.library, &format!("stm{place:02x}_mdl.arz"), &ids)?;
        Ok(Pieces::prepare(file, |i| usize::from(ids.contains(&i))))
    }
    fn enter_list(
        &mut self,
        game: &Game,
        i: usize,
        show: impl FnOnce(&mut Self) -> Result<bool>,
    ) -> Result<bool> {
        let place = Self::title_page(game, i);
        if self.titles.get_mut().as_ref().is_some_and(|(p, _)| *p == place) {
            return show(self);
        }
        let Some(mut pieces) = prepare_during(|| Self::prepare_titles(game, place), || show(self))? else {
            return Ok(false);
        };
        pieces.upload();
        *self.titles.get_mut() = Some((place, pieces));
        Ok(true)
    }
    fn title(&self, game: &Game, i: usize, y: f32) -> Result<()> {
        let m = &game.library.missions[&game.missions[i]];
        let place = Self::title_page(game, i);
        let mut titles = self.titles.borrow_mut();
        if titles.as_ref().is_none_or(|(p, _)| *p != place) {
            // The opening mission can go straight to the board.
            let mut pieces = Self::prepare_titles(game, place)?;
            pieces.upload();
            *titles = Some((place, pieces));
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
    fn raise(
        &mut self,
        game: &Game,
        s: &Campaign,
        missions: &[usize],
        list: map::List,
        up: bool,
        pad: &mut Pad,
        ui: &mut Ui,
    ) -> Result<bool> {
        for t in 1..=16 {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            self.step(s, pad);
            let share = eased(t, 16);
            ui.begin();
            self.land(game, s, self.flight.count, ui, true);
            self.list_at(game, missions, list, ui, 1., if up { share } else { 1. - share })?;
            ui.finish();
        }
        Ok(true)
    }
    fn list_at(
        &self,
        game: &Game,
        missions: &[usize],
        list: map::List,
        ui: &mut Ui,
        share: f32,
        rise: f32,
    ) -> Result<()> {
        let start = list.first;
        ui.overlay([0, 10, 24, (70. * share) as u8]);
        for (n, &i) in missions.iter().skip(start).take(5).enumerate() {
            let active = n + start == list.row;
            let base = 210. - 100. * n as f32;
            let y = base - 800. * (1. - share)
                + if active {
                    (380. - base) * rise
                } else {
                    -800. * rise
                };
            self.title(game, i, y)?;
            let top = 272. - y * 0.58;
            if active && rise == 0. && missions.len() > 1 {
                ui.text(128., top - 25., 44., ">", GOLD);
                ui.text(802., top - 25., 44., "<", GOLD);
            } else if !active {
                ui.rect([185., top - 26., 590., 52.], [0, 0, 0, 95]);
            }
        }
        if rise > 0. {
            return Ok(());
        }
        if self.flight.count % 70 < 50 {
            let projection = opengl::perspective(30f32.to_radians(), ASPECT, 1., 3000.);
            if start > 0 {
                self.art.draw(71, 0, at(0., 285., -1741.), projection, false);
            }
            if start + 5 < missions.len() {
                self.art.draw(
                    71,
                    0,
                    at(0., -265., -1741.) * Affine3A::from_rotation_z(std::f32::consts::PI),
                    projection,
                    false,
                );
            }
        }
        ui.rect([0., 497., 960., 47.], [8, 18, 40, 255]);
        ui.centred(
            480.,
            505.,
            25.,
            if missions.len() > 1 {
                "Up/Down   Choose   Left/Right   Page   Right stick   View   Cross   Briefing   Circle   Back"
            } else {
                "Right stick   View       Cross   Briefing       Circle   Back"
            },
            WHITE,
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
            ui.veil([0, 0, 0, settings.opacity(frame, leaving)]);
            ui.finish();
            if leaving.is_some_and(|start| frame >= start + settings.leave) {
                return Ok(0);
            }
            frame += 1;
        }
    }
    fn dialogue(
        &mut self,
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
                Fade::Black(32).towards(ui, game, Some(Destination::Keyboard), |ui, _| {
                    self.land(game, s, self.flight.count, ui, true);
                    Ok(())
                })?;
                if keyboard::edit(game, &mut s.name, keyboard::Kind::Player, pad, ui, audio)?.is_none() {
                    return Ok(false);
                }
                Fade::Black(32).enter(ui, |ui, _| {
                    self.land(game, s, self.flight.count, ui, true);
                    Ok(())
                })?;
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
                        self.step(s, pad);
                        self.land(game, s, self.flight.count, ui, true);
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

// Time a cold map load and a free-partner briefing without opening a save.
#[cfg(any(vita_debugger, feature = "preview"))]
pub(super) fn sample_map(game: &Game, pad: &mut Pad, ui: &mut Ui) -> Result<()> {
    let mut s = Campaign::new(game, 5)?;
    let mission = &game.library.missions[&game.missions[4]];
    let partners = s.partners(mission);
    s.place = number(&mission.values, "place") as usize;
    s.ally = partners[0];
    let start = micros();
    let mut map = Map::prepare(game)?;
    let decoded = micros();
    map.art.upload();
    map.start(game, &s, Some(4));
    let ready = micros();
    let mut draw = |map: &Map, ticks: std::ops::RangeInclusive<u32>| {
        for tick in ticks {
            pad.read();
            if pad.pressed & (START | QUIT) != 0 {
                return Ok(false);
            }
            ui.begin();
            map.draw(game, &s, tick, ui);
            if tick < 32 {
                ui.veil([0, 0, 0, ((32 - tick) * 255 / 32) as u8]);
            }
            ui.finish();
        }
        Ok(true)
    };
    if !draw(&map, 1..=44)? {
        return Ok(());
    }
    let Some(art) = prepare_during(|| briefing::Artwork::prepare(game, 4), || draw(&map, 45..=60))? else {
        return Ok(());
    };
    let shown = micros();
    let mut board = Briefing::assemble(game, &s, 4, &partners, art)?;
    let loaded = micros();
    for tick in 1..=60 {
        pad.read();
        if pad.pressed & (START | QUIT) != 0 {
            return Ok(());
        }
        if tick == 31 {
            board.open();
        }
        ui.begin();
        board.draw(&map, game, &s, ui)?;
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if tick == 60 {
            screenshot(ui, "full-partner.ppm")?;
        }
        ui.finish();
    }
    checkpoint!(
        "Story sample: decode_us={} upload_us={} map_60_us={} briefing_load_us={} briefing_60_us={}",
        decoded - start,
        ready - decoded,
        shown - ready,
        loaded - shown,
        micros() - loaded
    );
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_pages(game: &Game, ui: &mut Ui) -> Result<()> {
    let mut map = Map::load(game)?;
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
        map.start(game, &s, (i == 0).then_some(i));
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
            map.flight.begin(true, Some(arena(game, i)));
            for t in 1..=32 {
                map.flight.step(&map.layout, s.place, [128; 2]);
                if [4, 10, 16, 22, 32].contains(&t) {
                    ui.begin();
                    map.draw(game, &s, t, ui);
                    screenshot(ui, &format!("enter-{t}.ppm"))?;
                    ui.finish();
                }
            }
            map.samples(game, &s, ui)?;
            ui.begin();
            let active = map.missions(game, &s, s.place);
            map.draw_visit(game, &s, &active, Some(Visit::enter(s.replaying())), ui)?;
            screenshot(ui, "story-active.ppm")?;
            ui.finish();

            let mut replay = s.clone();
            replay.level = 2;
            replay.cleared.insert(
                0,
                map.by_place[s.place]
                    .iter()
                    .map(|&i| game.missions[i].clone())
                    .collect(),
            );
            replay.start_replay(game, 0)?;
            let cleared = map.missions(game, &replay, replay.place);
            ensure!(cleared.len() > 1 && cleared.contains(&i), "Replay choices");
            ui.begin();
            map.draw_visit(
                game,
                &replay,
                &cleared,
                Some(Visit::enter(replay.replaying())),
                ui,
            )?;
            screenshot(ui, "story-list.ppm")?;
            ui.finish();
            let m = &game.library.missions[id];
            let mut board = Briefing::load(game, &replay, i, &replay.partners(m))?;
            board.open();
            ui.begin();
            board.draw(&map, game, &replay, ui)?;
            screenshot(ui, "story-replay-brief.ppm")?;
            ui.finish();
            briefing::capture(&mut map, game, &s, ui)?;
            map.start(game, &s, None);
            for (tick, row) in [(5, 0), (20, 1), (40, 2)] {
                ui.begin();
                map.draw_pause(game, &s, ui, tick, row, None);
                screenshot(ui, &format!("pause-{row}.ppm"))?;
                ui.finish();
            }
            let mut late = s.clone();
            late.places.extend(0..=13);
            late.looks.insert(2, 6);
            late.looks.insert(0, 1);
            late.looks.insert(9, 5);
            for (location, stage, inside) in [(7, 13, false), (7, 13, true), (9, 15, true), (2, 2, true)] {
                late.place = location;
                map.flight = Flight::new(&map.layout, location, Some(stage), inside);
                ui.begin();
                map.draw(game, &late, 90, ui);
                screenshot(ui, &format!("zone-{stage}-{inside}.ppm"))?;
                ui.finish();
            }
        }
        s.finish(game, id, true, &[0], &[])?;
        while let Some(id) = s.immediate(game) {
            s.event(game, &id)?;
        }
    }
    drop(map);
    choice::capture(game, ui)?;
    garage::capture_page(game, ui, "garage")
}

// Exercise a saved final victory through the dialogue, movie, records and
// title handoff. Quitting on the first page must leave the ending available.
#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise_ending(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let mut session = Session::open(game)?;
    let s = &mut session.campaign;
    s.begun = true;
    s.battles = 137;
    s.losses = 12;
    s.place = 7;
    s.places.insert(7);
    let id = "mission_022".parse()?;
    let index = game
        .missions
        .iter()
        .position(|m| m == &id)
        .context("Final battle")?;
    let gifts = s.steps(game, &game.library.missions[&id].after_win)?;
    ensure!(s.over, "Ending trigger");
    s.pending_ending = Some(id);
    session.after = Some((index, true, Awards { drops: vec![], gifts }));
    session.resume = true;
    let stock = s.stock.clone();
    for resume in [false, true] {
        let mut buttons = std::collections::VecDeque::new();
        if resume {
            buttons.extend([0; 20]);
            buttons.extend([0, CROSS]);
            buttons.extend([0; 62]);
        }
        buttons.extend([0; 60]);
        buttons.push_back(START);
        buttons.extend([0; 150]);
        buttons.push_back(START);
        buttons.extend([0; 140]);
        if resume {
            for wait in [120, 5, 80, 90] {
                buttons.push_back(CROSS);
                buttons.extend(std::iter::repeat_n(0, wait));
            }
        }
        let mut pad = Pad {
            script: Some(buttons),
            ..Default::default()
        };
        let result = session.run(game, &mut pad, ui, audio, false)?;
        ensure!(
            if resume {
                matches!(result, Action::Opening)
            } else {
                matches!(result, Action::Quit)
            },
            "Ending navigation"
        );
        let s = &session.campaign;
        ensure!(
            s.pending_ending.is_some() != resume && s.over && s.battles == 137 && s.stock == stock,
            "Ending awarded twice"
        );
    }
    let next = session.campaign.next_round(game)?;
    ensure!(
        next.level == 1 && next.stock == stock && next.battles == 0 && next.pending_ending.is_none(),
        "Next campaign"
    );
    checkpoint!(
        "Story ending: final dialogue, movie skip, interruption, Continue ending and next playthrough passed"
    );
    Ok(())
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
        matches!(press(&[RIGHT, CROSS, DOWN, CROSS, CIRCLE], true)?, Action::Back),
        "Garage return"
    );
    let mut new_game = vec![0; 10];
    new_game.push(CROSS);
    new_game.extend([0; 31]);
    new_game.push(START);
    new_game.extend([0; 54]);
    new_game.push(START);
    new_game.extend([0; 48]);
    new_game.push(START);
    new_game.extend([0; 26]);
    new_game.push(CROSS);
    new_game.extend([0; 16]);
    ensure!(matches!(press(&new_game, false)?, Action::Fight(0)), "New game");
    ensure!(session.campaign.stock.slots() == [1, 0], "Force before Story");
    ensure!(session.take_battle() == Some(0), "Missing handoff");
    let mut scene = game.deploy(session.campaign.plan(game, &game.missions[0])?, 284857219, true)?;
    ending::preview(&mut scene)?;
    let won = scene.battle.outcome() == Some(BattleOutcome::Won(0));
    let before = session.campaign.records.ticks;
    session.finish(game, 0, &scene, won)?;
    let records = &session.campaign.records;
    ensure!(
        before > 0 && records.ticks == before + scene.timing.ticks,
        "Story time"
    );
    if let Some(partner @ 1..=13) = scene.partner {
        ensure!(
            records.commanders[partner - 1].beside == 1,
            "Partner counted incorrectly"
        );
    }
    for (side, commander) in &scene.commanders {
        if let Some(n @ 1..=13) = game.library.commanders.get(commander).and_then(|c| c.number) {
            let row = records.commanders[n as usize - 1];
            let count = if *side == 0 {
                row.beside
            } else if won {
                row.won
            } else {
                row.lost
            };
            ensure!(count == 1, "Commander {n} counted incorrectly");
        }
    }
    ensure!(
        scene.seen.len() >= 2 && scene.seen.is_subset(&session.campaign.stock.seen),
        "Story encounters missing from Collection"
    );
    drop(scene);
    ensure!(
        session.campaign.battles == 1 && session.campaign.stock.units[0].experience > 0,
        "Battle not credited"
    );
    let mut pad = Pad {
        script: Some(
            [0; 32]
                .into_iter()
                .chain([0, START, 0, START])
                .chain([0; 34])
                .chain([CIRCLE, 0, CIRCLE])
                .collect(),
        ),
        ..Default::default()
    };
    let mut menu = Menu::new(game);
    menu.story = Some(session);
    menu.page = Some(Page::Story);
    ensure!(
        menu.resume_story(game, &mut pad, ui).is_none() && menu.page.is_none(),
        "Map return"
    );
    let mut session = menu.story.take().context("Lost Story player")?;
    checkpoint!(
        "Story round trip: won={won}, energy={}, saved force={:?}",
        session.campaign.energy,
        session.campaign.stock.slots()
    );
    if won {
        // Continue at Little Hill, travel to Kakeru, leave the location once,
        // then enter again, skip the scene and accept the next mission.
        let buttons = [0; 20]
            .into_iter()
            .chain([0, CROSS])
            .chain([0; 94])
            .chain([0, START])
            .chain([0; 20])
            .chain([DOWN, 0, CROSS])
            .chain([0; 34])
            .chain([RIGHT, 0, RIGHT, 0, DOWN, 0, CROSS])
            .chain([0; 52])
            .chain([CIRCLE])
            .chain([0; 36])
            .chain([CROSS])
            .chain([0; 52])
            .chain([CROSS])
            .chain([0; 17])
            .chain([START])
            .chain([0; 52])
            .chain([CROSS])
            .chain([0; 32]);
        let mut pad = Pad {
            script: Some(buttons.collect()),
            ..Default::default()
        };
        ensure!(
            matches!(session.run(game, &mut pad, ui, audio, false)?, Action::Fight(1)),
            "Mission 2 handoff"
        );
        ensure!(
            session.campaign.home == 5 && session.campaign.place == 5 && session.campaign.battles == 1,
            "Map changed Story progress"
        );
        checkpoint!("Map: entered, backed out and accepted Mission 2 at place 5");
    }
    choice::exercise(game, ui, audio)?;
    Ok(())
}
