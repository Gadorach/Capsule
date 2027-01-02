//! Local Trade. Both players use the Vita controls in turn. Entering
//! review freezes the two offers; going back cancels both approvals.
use super::*;
use crate::campaign::{COLOURS, Campaign, MAX_OFFER, Pick, Stock, Store, exchange};
use crate::render::letters::Letters;
use capsule_model::text::TextFile;
use std::cmp::Reverse;

mod board;
use board::Board;

const ROWS: usize = 9;

#[derive(Default)]
struct List {
    rows: Vec<Pick>,
    current: usize,
    first: usize,
}

impl List {
    fn navigate(&mut self, buttons: u32) -> bool {
        let count = self.rows.len();
        if count < 2 {
            return false;
        }
        let old = self.current;
        let last = count - 1;
        self.current = if buttons & DOWN != 0 {
            wrap(old, 1, count)
        } else if buttons & UP != 0 {
            wrap(old, -1, count)
        } else if buttons & RIGHT != 0 {
            if old == last { 0 } else { (old + ROWS).min(last) }
        } else if buttons & LEFT != 0 {
            if old == 0 { last } else { old.saturating_sub(ROWS) }
        } else {
            return false;
        };
        self.first = self
            .first
            .clamp(self.current.saturating_sub(ROWS - 1), self.current);
        old != self.current
    }
}

struct Side<'a> {
    player: &'a Campaign,
    file: usize,
    lists: [List; 3],
    tab: usize,
    picks: Vec<Pick>,
    rarity: bool,
    codes: bool,
}

fn colour_index(colour: &str) -> usize {
    COLOURS.iter().position(|&c| c == colour).unwrap_or(0)
}

impl<'a> Side<'a> {
    fn new(game: &Game, file: usize, player: &'a Campaign) -> Result<Self> {
        let stock = &player.stock;
        let numbers = &game.table("borg_list")?.values;
        let mut lists: [List; 3] = Default::default();
        for (list, ids) in lists.iter_mut().zip([&stock.box_ids, &stock.stored]) {
            let mut sorted = ids.clone();
            sorted.sort_by_cached_key(|&i| {
                let unit = &stock.units[i];
                let name = game.index.entries[&unit.borg]
                    .name
                    .replace('・', "!")
                    .replace('ー', "#");
                (
                    name,
                    Reverse(colour_index(&unit.colour)),
                    Reverse(unit.level),
                    stock.memberships(i) != 0,
                )
            });
            list.rows.extend(sorted.into_iter().map(Pick::Borg));
        }
        let mut crystals: Vec<_> = (0..stock.crystals.len()).collect();
        crystals.sort_by_cached_key(|&i| {
            let (id, colour, part) = &stock.crystals[i];
            (
                crate::campaign::number(numbers, id.as_str()),
                Reverse(colour_index(colour)),
                *part,
            )
        });
        lists[2].rows.extend(crystals.into_iter().map(Pick::Crystal));
        Ok(Self {
            player,
            file,
            lists,
            tab: 0,
            picks: vec![],
            rarity: false,
            codes: false,
        })
    }

    fn toggle(&mut self, game: &Game) -> bool {
        let list = &self.lists[self.tab];
        let Some(&pick) = list.rows.get(list.current) else {
            return false;
        };
        if let Some(pos) = self.picks.iter().position(|p| *p == pick) {
            self.picks.remove(pos);
        } else if self.picks.len() < MAX_OFFER && pick.available(game, &self.player.stock) {
            self.picks.push(pick);
        } else {
            return false;
        }
        true
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Choose,
    Review {
        yes: bool,
    },
    Done,
}

#[derive(Default)]
struct Controls {
    active: usize,
    phase: Phase,
}

enum Event {
    Sound(i64),
    Exit,
    Save,
    Wait,
}

impl Controls {
    fn input(&mut self, game: &Game, sides: &mut [Side; 2], b: u32) -> Event {
        let side = &mut sides[self.active];
        match self.phase {
            Phase::Choose => {
                if b & CIRCLE != 0 {
                    return Event::Exit;
                }
                if b & START != 0 {
                    if sides.iter().all(|s| s.picks.is_empty()) {
                        return Event::Sound(125);
                    }
                    self.active = 0;
                    self.phase = Phase::Review { yes: false };
                    return Event::Sound(122);
                }
                if b & CROSS != 0 {
                    return Event::Sound(if side.toggle(game) { 122 } else { 125 });
                }
                if b & SQUARE != 0 {
                    self.active ^= 1;
                } else if b & (L | R) != 0 {
                    side.tab = wrap(side.tab, if b & R != 0 { 1 } else { -1 }, 3);
                } else if b & TRIANGLE != 0 {
                    side.rarity = !side.rarity;
                } else if b & SELECT != 0 && side.tab == 2 {
                    side.codes = !side.codes;
                } else if !side.lists[side.tab].navigate(b) {
                    return Event::Wait;
                }
                Event::Sound(119)
            }
            Phase::Review { yes } => {
                if b & CIRCLE != 0 || b & CROSS != 0 && !yes {
                    self.phase = Phase::Choose;
                    return Event::Sound(123);
                }
                if b & CROSS != 0 {
                    if self.active == 1 {
                        return Event::Save;
                    }
                    self.active = 1;
                    self.phase = Phase::Review { yes: false };
                    return Event::Sound(122);
                }
                if b & (LEFT | RIGHT) != 0 {
                    self.phase = Phase::Review { yes: b & LEFT != 0 };
                    return Event::Sound(119);
                }
                Event::Wait
            }
            Phase::Done if b & (CROSS | CIRCLE | START) != 0 => Event::Exit,
            Phase::Done => Event::Wait,
        }
    }
}

fn choose_files(
    game: &Game,
    font: &TextFile,
    board: &Board<'_>,
    initial: usize,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Option<[usize; 2]>> {
    let mut names = Vec::new();
    let mut unreadable = false;
    for index in 0..Store::PLAYERS {
        let file = match Store::player(game, index) {
            Ok((_, Some(s))) if s.pending_reward().is_none() && s.pending_ending.is_none() => Ok((
                collection::letters(game, font, &s.name, 0),
                s.stock.units.len(),
                s.stock.crystals.len(),
            )),
            Ok((_, Some(_))) => Err("Finish Story results first"),
            Ok((_, None)) => Err("Empty"),
            Err(e) => {
                checkpoint!("Trade file {}: {e:#}", index + 1);
                unreadable = true;
                Err("Cannot load")
            }
        };
        names.push(file);
    }
    pick_files(board, &names, unreadable, initial, pad, ui, audio)
}

type FileRow = Result<(Letters, usize, usize), &'static str>;

fn pick_files(
    board: &Board<'_>,
    names: &[FileRow],
    unreadable: bool,
    initial: usize,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Option<[usize; 2]>> {
    let mut cursor = initial;
    let mut first = None;
    let mut repeat = Repeat::default();
    let mut arriving = true;
    loop {
        let draw = |ui: &mut Ui, _: u32| -> Result<()> {
            board.files(ui, first, cursor);
            for side in 0..2 {
                let x = side as f32 * 480.;
                let active = side == usize::from(first.is_some());
                ui.centred(
                    x + 240.,
                    98.,
                    27.,
                    if active {
                        "Choose player"
                    } else if side == 0 {
                        "Ready"
                    } else {
                        "Waiting"
                    },
                    WHITE,
                );
                for (i, file) in names.iter().enumerate() {
                    let y = 174. + i as f32 * 58.4;
                    let colour = if (active && i == cursor) || (side == 0 && first == Some(i)) {
                        [50, 28, 7, 255]
                    } else if !active || first == Some(i) {
                        [199, 203, 226, 255]
                    } else {
                        WHITE
                    };
                    ui.text(x + 25., y, 23., &format!("P{}", i + 1), colour);
                    match file {
                        Ok((name, units, parts)) => {
                            name.draw(usize::MAX, [x + 76., y - 2.], 1., 17.);
                            ui.text(
                                x + 260.,
                                y,
                                20.,
                                &format!("{units} borgs   {parts} crystals"),
                                colour,
                            );
                        }
                        Err(message) => ui.text(x + 76., y, 22., message, colour),
                    }
                }
            }
            let hint = if unreadable {
                "Check unreadable files at the desk."
            } else if names.iter().filter(|n| n.is_ok()).count() < 2 {
                "Use Select at the desk to add a player."
            } else {
                ""
            };
            ui.centred(if first.is_none() { 240. } else { 720. }, 431., 23., hint, WHITE);
            Ok(())
        };
        if std::mem::take(&mut arriving) {
            Fade::Light(32).enter(ui, draw)?;
        }
        ui.begin();
        draw(ui, 0)?;
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if preview_capture() && first.is_some() && cursor == 3 {
            screenshot(ui, "trade-files.ppm")?;
        }
        ui.finish();
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(None);
        }
        if b & CIRCLE != 0 {
            if let Some(i) = first {
                first = None;
                cursor = i;
            } else {
                Fade::Black(32).leave(ui, draw)?;
                return Ok(None);
            }
        } else if b & (UP | DOWN) != 0 {
            cursor = wrap(cursor, if b & DOWN != 0 { 1 } else { -1 }, names.len());
            audio.sound(119);
        } else if b & CROSS != 0 {
            if names[cursor].is_err() || first == Some(cursor) {
                audio.sound(125);
                continue;
            }
            audio.sound(122);
            if let Some(i) = first {
                Fade::Black(32).leave(ui, draw)?;
                return Ok(Some([i, cursor]));
            }
            first = Some(cursor);
            cursor = (1..names.len())
                .map(|n| (cursor + n) % names.len())
                .find(|&i| names[i].is_ok())
                .unwrap_or(cursor);
        }
    }
}

pub(super) fn run(
    menu: &mut Menu,
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<bool> {
    let font = collection::text_file(game, "msg00.mdt")?;
    let mut board = Board::new(game, &font)?;
    audio.music(&game.library, 4, 1.);
    let Some(slots) = choose_files(game, &font, &board, menu.player, pad, ui, audio)? else {
        return Ok(pad.pressed & QUIT == 0);
    };
    blackout(ui);
    let load = |i| Store::player(game, i)?.1.context("Missing player");
    let players = [load(slots[0])?, load(slots[1])?];
    let mut sides = [
        Side::new(game, slots[0], &players[0])?,
        Side::new(game, slots[1], &players[1])?,
    ];
    let mut controls = Controls::default();
    let mut repeat = Repeat::default();
    Fade::Black(32).enter(ui, |ui, _| board.draw(game, ui, &sides, &controls))?;
    loop {
        ui.begin();
        board.draw(game, ui, &sides, &controls)?;
        ui.finish();
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        let previous = controls.phase;
        match controls.input(game, &mut sides, pad.pressed | repeat.read(pad)) {
            Event::Exit => {
                audio.sound(123);
                Fade::Black(32).leave(ui, |ui, _| board.draw(game, ui, &sides, &controls))?;
                return Ok(true);
            }
            Event::Sound(sound) => {
                audio.sound(sound);
                if previous == Phase::Choose && matches!(controls.phase, Phase::Review { .. }) {
                    for _ in 0..10 {
                        ui.begin();
                        board.draw(game, ui, &sides, &controls)?;
                        ui.finish();
                    }
                }
            }
            Event::Wait => (),
            Event::Save => {
                let before = players.each_ref();
                let result = exchange(game, before, [&sides[0].picks, &sides[1].picks]);
                let (after, rewards) = match result {
                    Ok(result) => result,
                    Err(e) => {
                        report(&e, pad, ui);
                        controls.phase = Phase::Choose;
                        continue;
                    }
                };
                Fade::Black(32).leave(ui, |ui, _| board.draw(game, ui, &sides, &controls))?;
                let refresh = slots.contains(&menu.player) && menu.story.is_some();
                // A disk failure may leave a committed trade awaiting recovery.
                // Never allow a stale menu session to overwrite either player.
                if refresh {
                    menu.story = None;
                    menu.quick_force = None;
                    menu.force_battle = None;
                }
                Store::save_trade(game, slots, before, after)?;
                if refresh {
                    menu.story = Some(story::Session::saved(game, menu.player)?);
                }
                audio.sound(122);
                for items in rewards {
                    if !story::rewards::show(game, &items, pad, ui, audio)? {
                        return Ok(false);
                    }
                }
                controls.phase = Phase::Done;
                Fade::Black(32).enter(ui, |ui, _| board.draw(game, ui, &sides, &controls))?;
            }
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn examples(game: &Game) -> Result<[Campaign; 2]> {
    let mut players = [Campaign::new(game, 1)?, Campaign::new(game, 2)?];
    for (i, p) in players.iter_mut().enumerate() {
        p.name = ["Kou", "Kakeru"][i].into();
        for n in 0..11 {
            let mut copy = p.stock.units[1 + n % 2].clone();
            copy.level = n % 10;
            copy.experience = 100 * n as u32;
            copy.colour = COLOURS[n % 6].into();
            p.stock.box_ids.push(p.stock.units.len());
            p.stock.units.push(copy);
        }
        p.stock.transfer(false, 4);
        let pair = game
            .table("borg_recipes")?
            .values
            .iter()
            .find(|(_, r)| r.get("parts").and_then(toml::Value::as_integer) == Some(2))
            .context("Two-part recipe")?
            .0
            .parse()?;
        p.stock.crystals.push((pair, "normal".into(), i as u32 + 1));
    }
    Ok(players)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_page(game: &Game, ui: &mut Ui) -> Result<()> {
    let players = examples(game)?;
    let sides = [Side::new(game, 0, &players[0])?, Side::new(game, 1, &players[1])?];
    let font = collection::text_file(game, "msg00.mdt")?;
    let mut board = Board::new(game, &font)?;
    ui.begin();
    board.draw(game, ui, &sides, &Controls::default())?;
    capture(ui, "page-4", true)?;
    ui.finish();
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    let players = examples(game)?;
    let mut sides = [Side::new(game, 2, &players[0])?, Side::new(game, 3, &players[1])?];
    let font = collection::text_file(game, "msg00.mdt")?;
    let mut board = Board::new(game, &font)?;
    let mut controls = Controls::default();
    let mut names = vec![Err("Empty"), Err("Empty")];
    for player in &players {
        names.push(Ok((
            collection::letters(game, &font, &player.name, 0),
            player.stock.units.len(),
            player.stock.crystals.len(),
        )));
    }
    // Choosing the first file already advances to the next readable one.
    pad.script = Some([0, CROSS, 0, CROSS].into());
    ensure!(
        pick_files(&board, &names, false, 2, pad, ui, audio)? == Some([2, 3]),
        "Trade player selection"
    );
    pad.script = None;
    let mut committed = false;
    for (buttons, page) in [
        (0, "stock"),
        (RIGHT, "paged"),
        (TRIANGLE, "rarity"),
        (TRIANGLE, ""),
        (R, "warehouse"),
        (CROSS, "picked"),
        (SQUARE, "guest"),
        (L, "crystal"),
        (SELECT, "code"),
        (CROSS, "both"),
        (START, "review"),
        (LEFT, "yes"),
        (CROSS, "second"),
        (CROSS, "declined"),
        (START, "again"),
        (LEFT, ""),
        (CROSS, ""),
        (LEFT, ""),
        (CROSS, "done"),
    ] {
        pad.update(0);
        pad.update(buttons);
        if buttons == SELECT {
            pad.update(0);
        }
        match controls.input(game, &mut sides, pad.pressed) {
            Event::Sound(id) => audio.sound(id),
            Event::Save => {
                ensure!(page == "done" && !committed, "Premature trade");
                let (result, awards) =
                    exchange(game, players.each_ref(), [&sides[0].picks, &sides[1].picks])?;
                ensure!(
                    awards[0].len() == 1 && result[1].stock.crystals.is_empty(),
                    "Trade completion"
                );
                committed = true;
                controls.phase = Phase::Done;
            }
            _ => (),
        }
        if buttons == START {
            for _ in 0..35 {
                ui.begin();
                board.draw(game, ui, &sides, &controls)?;
                ui.finish();
            }
        }
        ui.begin();
        board.draw(game, ui, &sides, &controls)?;
        if !page.is_empty() {
            capture(ui, &format!("trade-{page}"), true)?;
        }
        ui.finish();
    }
    ensure!(committed, "Missing second confirmation");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paging_and_wrapping_keep_the_cursor_on_screen() {
        for len in [0, 1, 8, 9, 10, 2000] {
            let mut list = List {
                rows: (0..len).map(Pick::Borg).collect(),
                ..Default::default()
            };
            for button in [UP, DOWN, LEFT, RIGHT, RIGHT, UP, DOWN, LEFT] {
                list.navigate(button);
                assert!(list.current < len.max(1));
                assert!((list.first..list.first + ROWS).contains(&list.current));
            }
        }
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn trade_needs_two_explicit_approvals_and_rejects_locked_or_excess_picks() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut a = Campaign::new(&game, 11)?;
        let b = Campaign::new(&game, 12)?;
        for _ in 0..8 {
            a.stock.box_ids.push(a.stock.units.len());
            a.stock.units.push(a.stock.units[1].clone());
        }
        let mut sides = [Side::new(&game, 0, &a)?, Side::new(&game, 1, &b)?];
        let mut controls = Controls::default();
        assert!(matches!(
            controls.input(&game, &mut sides, START),
            Event::Sound(125)
        ));
        for i in 0..sides[0].lists[0].rows.len() {
            sides[0].lists[0].current = i;
            let blocked = sides[0].lists[0].rows[i] == Pick::Borg(0) || sides[0].picks.len() == MAX_OFFER;
            assert_eq!(
                matches!(controls.input(&game, &mut sides, CROSS), Event::Sound(125)),
                blocked
            );
        }
        assert_eq!(sides[0].picks.len(), MAX_OFFER);
        for input in [
            START, CROSS, START, LEFT, CROSS, CROSS, START, LEFT, CROSS, CIRCLE,
        ] {
            assert!(!matches!(controls.input(&game, &mut sides, input), Event::Save));
        }
        assert!(controls.phase == Phase::Choose);
        for input in [START, LEFT, CROSS, LEFT] {
            assert!(!matches!(controls.input(&game, &mut sides, input), Event::Save));
        }
        assert!(matches!(controls.input(&game, &mut sides, CROSS), Event::Save));
        Ok(())
    }
}
