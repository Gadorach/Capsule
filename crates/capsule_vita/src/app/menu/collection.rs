//! Disc-ordered collection. Keep undiscovered numbers in the list, but
//! never let their names or ranks participate in a sort.
use super::*;
use crate::campaign::Stock;
use crate::render::{
    letters::{Letters, width},
    screen::{self, Pieces},
};
use capsule_content::{asset::AssetReference, definition::common::DefinitionId as Id};
use capsule_model::text::TextFile;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
pub(super) mod sheet;

const ROWS: usize = 13;
#[derive(Deserialize)]
struct Union {
    borgs: [Id; 2],
    makes: Id,
}
#[derive(Deserialize)]
struct Part {
    piece: usize,
    kind: usize,
    place: [f32; 3],
    #[serde(default)]
    rank: i32,
}
fn parts(game: &Game, name: &str) -> Result<Vec<Part>> {
    game.table(name)?
        .rows
        .iter()
        .map(|r| Ok(toml::Value::Table(r.clone()).try_into()?))
        .collect()
}
pub(super) fn translation(game: &Game, table: &str, row: usize) -> Result<String> {
    let values = game
        .field(table, row, "text")?
        .as_table()
        .context("Collection text")?;
    Ok(values
        .get("en")
        .or_else(|| values.get("ja"))
        .or_else(|| values.values().next())
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .into())
}
pub(super) fn text_file(game: &Game, file: &str) -> Result<TextFile> {
    Ok(game
        .library
        .assets
        .decode(&AssetReference::whole(file.to_owned().try_into()?))?)
}
pub(super) fn letters(game: &Game, font: &TextFile, words: &str, ink: usize) -> Letters {
    Letters::new(
        font,
        game.library.palettes.values().next().expect("Story palette"),
        &font.write(words),
        game.library.letter_width,
        ink,
    )
}
fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}
fn size(x: f32, y: f32) -> Affine3A {
    Affine3A::from_scale(Vec3::new(x, y, 1.))
}

struct Entry {
    number: usize,
    roster: usize,
    name: String,
    key: String,
    tribe: usize,
    rarity: usize,
    owned: bool,
    known: bool,
}
struct List {
    entries: Vec<Entry>,
    count: usize,
    first: usize,
    cursor: usize,
    order: usize,
}
impl List {
    fn load(game: &Game, stock: Option<&Stock>) -> Result<Self> {
        let mut owned = BTreeSet::new();
        let mut seen = BTreeSet::new();
        if let Some(stock) = stock {
            // Inventory and the leader upgrade also recover older saves.
            owned.extend(stock.units.iter().map(|u| u.borg.clone()));
            owned.extend(stock.owned.iter().map(|(id, _)| id.clone()));
            if owned.contains(&"pl0629".parse::<Id>()?) {
                owned.insert("pl0615".parse()?);
            }
            let unions: Vec<Union> = game.table("stock")?.values["unions"].clone().try_into()?;
            for u in unions {
                if u.borgs.iter().all(|id| owned.contains(id)) {
                    owned.insert(u.makes);
                }
            }
            seen.extend(stock.seen.iter().map(|(id, _)| id.clone()));
        }
        let unknown = translation(game, "unknown_borg", 0)?;
        let mut entries = Vec::new();
        for (i, row) in game.table("borg_list")?.rows.iter().enumerate() {
            let id: Id = row["borg"].clone().try_into()?;
            // The final disc number is reserved for an unavailable borg.
            let Some(roster) = game.roster.iter().position(|n| *n == id) else {
                continue;
            };
            let owned = owned.contains(&id);
            let known = owned || seen.contains(&id);
            let (tribe, rarity) = if known {
                let &(tribe, rarities) = game.index.collection.get(&id).context("Collection rank")?;
                (tribe, rarities[0])
            } else {
                (20, 5)
            };
            let name = if known {
                game.index.entries[&id].name.clone()
            } else {
                unknown.clone()
            };
            let key = name.replace('・', "!").replace('ー', "#");
            entries.push(Entry {
                number: i + 1,
                roster,
                name,
                key,
                tribe: tribe.into(),
                rarity: rarity.into(),
                known,
                owned,
            });
        }
        ensure!(!entries.is_empty(), "Missing collection");
        let count = entries.iter().rposition(|e| e.known).map_or(1, |i| i + 1);
        Ok(Self {
            entries,
            count,
            first: 0,
            cursor: 0,
            order: 0,
        })
    }
    fn current(&self) -> &Entry {
        &self.entries[self.cursor]
    }
    fn sort(&mut self) {
        let number = self.current().number;
        let line = self.cursor - self.first;
        self.order = (self.order + 1) % 4;
        let entries = &mut self.entries[..self.count];
        entries.sort_by(|a, b| {
            match self.order {
                1 => (!a.known, &a.key).cmp(&(!b.known, &b.key)),
                2 => a.tribe.cmp(&b.tribe),
                3 => (!a.known, b.rarity).cmp(&(!b.known, a.rarity)),
                _ => std::cmp::Ordering::Equal,
            }
            .then(a.number.cmp(&b.number))
        });
        self.cursor = entries.iter().position(|e| e.number == number).unwrap();
        self.first = self
            .cursor
            .saturating_sub(line)
            .min(self.count.saturating_sub(ROWS));
    }
    fn navigate(&mut self, b: u32) -> bool {
        let old = self.cursor;
        let last = self.count - 1;
        if b & DOWN != 0 {
            self.cursor = wrap(old, 1, self.count);
        } else if b & UP != 0 {
            self.cursor = wrap(old, -1, self.count);
        } else if b & (RIGHT | R) != 0 {
            self.cursor = if old == last { 0 } else { (old + ROWS).min(last) };
            self.first = (self.first + ROWS).min(self.count.saturating_sub(ROWS));
        } else if b & (LEFT | L) != 0 {
            self.cursor = if old == 0 { last } else { old.saturating_sub(ROWS) };
            self.first = self.first.saturating_sub(ROWS);
        }
        self.first = self
            .first
            .clamp(self.cursor.saturating_sub(ROWS - 1), self.cursor);
        self.cursor != old
    }
}

pub(super) struct Board {
    art: Pieces,
    frame: Vec<Part>,
    line: Vec<Part>,
    font: TextFile,
    orders: Vec<Letters>,
    names: BTreeMap<(usize, bool), Letters>,
    tick: u32,
    pulse: u32,
}
impl Board {
    pub(super) fn frames(i: usize) -> usize {
        match i {
            0 | 1 | 3..=9 | 48 => 1,
            2 => 2,
            10 => 10,
            11..=31 => 3,
            _ => 0,
        }
    }
    fn load(game: &Game, ui: &mut Ui) -> Result<Self> {
        let art = Pieces::new(Destination::Collection.load(game, ui)?, Self::frames);
        let font = text_file(game, "msg00.mdt")?;
        ensure!(!game.library.palettes.is_empty(), "Missing collection palette");
        let orders = (0..5)
            .map(|i| {
                Ok(letters(
                    game,
                    &font,
                    &translation(game, "collection_orders", i)?,
                    24,
                ))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            art,
            frame: parts(game, "collection_frame")?,
            line: parts(game, "collection_line")?,
            font,
            orders,
            names: Default::default(),
            tick: 0,
            pulse: 0,
        })
    }
    fn draw(&mut self, game: &Game, list: &List, ui: &mut Ui) {
        let camera = opengl::perspective(30f32.to_radians(), ASPECT, 1., 1000.);
        let stretch = ASPECT * 0.75;
        let focus = list.cursor - list.first;
        for part in &self.frame {
            let [x, y, z] = part.place;
            match part.kind {
                0 if part.piece == 0 => self
                    .art
                    .draw(0, 0, at(x, y, z) * size(stretch, 1.), camera, false),
                2 | 3 if self.tick % 71 < 50 => self.art.draw(
                    part.piece,
                    0,
                    at(x, y, z)
                        * Affine3A::from_rotation_z(if part.kind == 3 { std::f32::consts::PI } else { 0. }),
                    camera,
                    false,
                ),
                _ => (),
            }
        }
        let rows = &list.entries[list.first..(list.first + ROWS).min(list.entries.len())];
        self.names
            .retain(|&(n, _), _| n == 0 || rows.iter().any(|e| e.number == n));
        for (index, e) in rows.iter().enumerate() {
            let selected = focus == index;
            let lower = 10. * index as f32;
            for part in &self.line {
                let [x, y, z] = part.place;
                let (id, look) = match part.kind {
                    5 => (part.piece, 0),
                    6 => (part.piece, usize::from(selected)),
                    8 if e.owned => (part.piece, 0),
                    9 => (
                        part.piece + e.tribe,
                        if selected {
                            1
                        } else if e.known {
                            0
                        } else {
                            2
                        },
                    ),
                    10 if e.known => (part.piece + e.rarity, 0),
                    11..=13 => (part.piece, e.number / 10usize.pow((part.kind - 11) as u32) % 10),
                    _ => continue,
                };
                let scale = if selected && part.kind != 5 { 1.1 } else { 1. };
                let place =
                    at(x * stretch, y - lower, z) * size(if part.kind == 5 { stretch } else { scale }, scale);
                self.art.draw(id, look, place, camera, false);
                if selected && part.kind == 5 {
                    let bar = self.frame.iter().find(|p| p.kind == 4).unwrap();
                    let [x, y, z] = bar.place;
                    let alpha =
                        0.75 + 0.25 * (std::f32::consts::TAU * (self.pulse % 120) as f32 / 120.).cos();
                    self.art.paint(
                        bar.piece,
                        0,
                        at(x, y - lower, z) * size(stretch, 1.),
                        camera,
                        false,
                        [1., 1., 1., alpha],
                    );
                }
            }
            let key = (if e.known { e.number } else { 0 }, selected);
            let ink = if selected {
                26
            } else if e.known {
                24
            } else {
                25
            };
            let name = self
                .names
                .entry(key)
                .or_insert_with(|| letters(game, &self.font, &e.name, ink));
            let px = if selected { 21. } else { 18. };
            name.draw(
                usize::MAX,
                [190., 129. + index as f32 * 27.82 - px * 0.06],
                px / 20.,
                px,
            );
        }
        self.orders[0].draw(usize::MAX, [669., 56.], 0.95, 19.);
        self.orders[list.order + 1].draw(usize::MAX, [765., 56.], 0.95, 19.);
        ui.menu_word(58., 519., "D-pad   Browse");
        ui.prompt(240., 519., SQUARE, "Sort");
        ui.prompt(378., 519., CROSS, "Details");
        ui.prompt(566., 519., SELECT, "Use as leader");
        ui.prompt(810., 519., CIRCLE, "Back");
        self.tick = self.tick.wrapping_add(1);
        self.pulse = self.pulse.wrapping_add(1);
    }
}

pub(super) enum Action {
    Back,
    Leader(usize),
    Quit,
}
pub(super) fn run(
    game: &Game,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    preview: &mut Preview,
    stock: Option<&Stock>,
) -> Result<Action> {
    let mut list = List::load(game, stock)?;
    let mut board = Board::load(game, ui)?;
    let mut repeat = Repeat::default();
    audio.music(&game.library, 6, 1.);
    let fade = |board: &mut Board, list: &List, ui: &mut Ui, shade: Fade, leaving| {
        shade.play(ui, leaving, |ui, _| {
            board.draw(game, list, ui);
            Ok(())
        })
    };
    fade(&mut board, &list, ui, Fade::Light(32), false)?;
    loop {
        pad.read();
        let b = pad.pressed | repeat.read(pad);
        if b & QUIT != 0 {
            return Ok(Action::Quit);
        }
        if b & CIRCLE != 0 {
            audio.sound(123);
            fade(&mut board, &list, ui, Fade::Black(32), true)?;
            return Ok(Action::Back);
        }
        if b & SQUARE != 0 {
            list.sort();
            audio.sound(119);
        } else if b & (CROSS | TRIANGLE | SELECT) != 0 {
            let e = list.current();
            if !e.known {
                audio.sound(125);
            } else if b & SELECT != 0 {
                audio.sound(122);
                fade(&mut board, &list, ui, Fade::Black(32), true)?;
                return Ok(Action::Leader(e.roster));
            } else {
                audio.sound(122);
                fade(&mut board, &list, ui, Fade::Black(8), true)?;
                if !sheet::show(game, e, pad, ui, audio, preview, &board.font)? {
                    return Ok(Action::Quit);
                }
                fade(&mut board, &list, ui, Fade::Black(8), false)?;
                repeat = Repeat::default();
            }
        } else if list.navigate(b) {
            board.pulse = 0;
            audio.sound(119);
        }
        ui.begin();
        board.draw(game, &list, ui);
        ui.finish();
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture_page(game: &Game, ui: &mut Ui) -> Result<()> {
    let stock = crate::campaign::Campaign::new(game, 1)?.stock;
    let list = List::load(game, Some(&stock))?;
    let mut board = Board::load(game, ui)?;
    ui.begin();
    board.draw(game, &list, ui);
    screenshot(ui, "page-6.ppm")?;
    ui.finish();
    Ok(())
}
#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, ui: &mut Ui, preview: &mut Preview, audio: &mut Audio<'_>) -> Result<()> {
    let mut stock = crate::campaign::Campaign::new(game, 1)?.stock;
    for row in &game.table("borg_list")?.rows {
        let id: Id = row["borg"].clone().try_into()?;
        stock.seen.insert((id, "normal".into()));
    }
    let mut list = List::load(game, Some(&stock))?;
    let mut board = Board::load(game, ui)?;
    for i in 0..4 {
        ui.begin();
        board.draw(game, &list, ui);
        screenshot(ui, &format!("collection-{i}.ppm"))?;
        ui.finish();
        list.sort();
    }
    ensure!(list.cursor == 0, "Selection lost while sorting");
    sheet::capture(game, list.current(), ui, preview, audio, &board.font)?;
    list.navigate(UP);
    ui.begin();
    board.draw(game, &list, ui);
    screenshot(ui, "collection-last.ppm")?;
    ui.finish();
    sheet::capture(game, list.current(), ui, preview, audio, &board.font)?;
    let mut pad = Pad {
        script: Some([0, CROSS, 0, SQUARE, 0, RIGHT, 0, CIRCLE].into()),
        ..Default::default()
    };
    ensure!(
        matches!(run(game, &mut pad, ui, audio, preview, None)?, Action::Back),
        "Empty collection"
    );
    drop(board);
    sheet::capture_stock(game, &mut stock, ui, audio)?;
    checkpoint!(
        "Collection: {} entries, sorted four ways; returned from owned and seen sheets",
        list.count
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn collection_preserves_known_numbers_and_ownership() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut empty = List::load(&game, None)?;
        assert_eq!(empty.count, 1);
        assert!(!empty.current().known && !empty.navigate(DOWN));
        let mut stock = crate::campaign::Campaign::new(&game, 5)?.stock;
        stock.units.clear();
        stock.owned = [
            ("pl0000".parse()?, "normal".into()),
            ("pl0001".parse()?, "gold".into()),
        ]
        .into();
        stock.seen.insert(("pl0004".parse()?, "normal".into()));
        let mut list = List::load(&game, Some(&stock))?;
        assert_eq!((list.count, list.entries.len()), (19, 206));
        for (b, n) in [
            (UP, 19),
            (DOWN, 1),
            (LEFT, 19),
            (RIGHT, 1),
            (RIGHT, 14),
            (RIGHT, 19),
            (LEFT, 6),
        ] {
            assert!(list.navigate(b));
            assert_eq!(list.current().number, n);
        }
        list.navigate(RIGHT);
        assert!(list.current().known && !list.current().owned);
        for _ in 0..4 {
            list.sort();
            assert_eq!(list.current().number, 19);
            if list.order != 0 {
                assert!(list.entries[..3].iter().all(|e| e.known));
            }
        }
        stock.owned.clear();
        stock.seen.clear();
        for id in ["pl0505", "pl0506"] {
            stock.owned.insert((id.parse()?, "normal".into()));
        }
        let list = List::load(&game, Some(&stock))?;
        assert!(
            list.entries
                .iter()
                .any(|e| game.roster[e.roster].as_str() == "pl0503" && e.owned)
        );
        Ok(())
    }
}
