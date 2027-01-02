//! Roster, warehouse and Data Crystals. Sort references to the stock; the
//! cell order and the order in which the force deploys are independent.
use super::manage::{Choice, Popup};
use super::*;
use crate::campaign::{COLOURS, Pick};
use crate::render::letters::Letters;
use capsule_model::text::TextFile;
use std::collections::BTreeMap;

fn projection() -> Mat4 {
    opengl::perspective(30f32.to_radians(), ASPECT, 1., 1200.)
}

#[test]
fn widescreen_list_columns_follow_their_own_edge() {
    let camera = projection();
    let x = |side, point| (1. + screen::held(camera, side).project_point3(point).x) * 480.;
    for (side, point, expected) in [
        (-1., Vec3::new(-69.37, 47.5, -364.7), 169.6),
        (-1., Vec3::new(-49.6, 74.2, -336.), 212.8),
        (1., Vec3::new(70.5, 69.3, -334.6), 811.2),
        (0., Vec3::new(0., -54.5, -315.2), 480.),
    ] {
        assert!((x(side, point) - expected).abs() < 0.5);
    }
}

pub(super) fn fit(deck: &mut Pieces) {
    // garage.toml: only the frame opens at the seam. On the other
    // pieces only vertices at the original screen edges move outwards.
    for (id, x, z) in [
        (77, 0., -433.),
        (78, -33., -335.),
        (80, 0., -364.),
        (153, -37.3, -348.3),
        (84, 2.6, -365.),
        (85, 0., -364.8),
        (163, 0., -315.2),
    ] {
        let seam = matches!(id, 77 | 78 | 80 | 153).then_some(0.11);
        deck.reach(id, Vec3::new(x, 0., z), projection(), seam);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    Roster,
    Warehouse,
    Crystals,
}
impl Page {
    fn lines(self) -> usize {
        if self == Self::Crystals { 10 } else { 13 }
    }
    fn next(self, back: bool) -> Option<Self> {
        match (self, back) {
            (Self::Warehouse, false) => Some(Self::Crystals),
            (Self::Crystals, true) => Some(Self::Warehouse),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Level,
    Number,
    Rarity,
    Energy,
    Borg,
    Name,
}
#[derive(Copy, Clone)]
pub(super) struct SortOrder([(Field, bool); 4]);
const ORDER: [(Field, bool); 6] = [
    (Field::Level, true),
    (Field::Number, false),
    (Field::Rarity, true),
    (Field::Energy, true),
    (Field::Borg, false),
    (Field::Name, false),
];
struct Row {
    // Position on the original page, plus the stock index when it is a unit.
    position: usize,
    unit: Option<usize>,
    colour: usize,
    tribe: usize,
    rarity: usize,
    name: String,
    key: String,
    level: usize,
    exp: u32,
    cost: u32,
    number: usize,
    part: usize,
}
impl Row {
    fn pick(&self) -> Pick {
        self.unit.map_or(Pick::Crystal(self.position), Pick::Borg)
    }
    fn compare(&self, b: &Self, field: Field) -> std::cmp::Ordering {
        match field {
            Field::Level => (self.level, self.exp).cmp(&(b.level, b.exp)),
            Field::Number => self
                .unit
                .unwrap_or(self.position)
                .cmp(&b.unit.unwrap_or(b.position)),
            Field::Rarity => self.rarity.cmp(&b.rarity),
            Field::Energy => self.cost.cmp(&b.cost),
            Field::Borg => (self.number, self.part, self.colour).cmp(&(b.number, b.part, b.colour)),
            Field::Name => self.key.cmp(&b.key),
        }
    }
}
struct List {
    page: Page,
    rows: Vec<Row>,
    order: [(Field, bool); 4],
    tribe: Option<usize>,
    by_tribe: bool,
    cursor: usize,
    first: usize,
}
impl List {
    fn new(page: Page) -> Self {
        Self {
            page,
            rows: Vec::new(),
            order: [ORDER[1], ORDER[4], ORDER[5], ORDER[1]],
            tribe: None,
            by_tribe: false,
            cursor: 0,
            first: 0,
        }
    }
    fn fill(&mut self, game: &Game, s: &Stock) -> Result<()> {
        self.rows.clear();
        let numbers = &game.table("borg_list")?.values;
        let count = match self.page {
            Page::Roster => s.box_ids.len(),
            Page::Warehouse => s.stored.len(),
            Page::Crystals => s.crystals.len(),
        };
        let prefix = if self.page == Page::Crystals {
            collection::translation(game, "crystal_name", 0)?
        } else {
            String::new()
        };
        for position in 0..count {
            let (unit, id, colour, part) = match self.page {
                Page::Roster | Page::Warehouse => {
                    let i = if self.page == Page::Roster {
                        s.box_ids[position]
                    } else {
                        s.stored[position]
                    };
                    let u = &s.units[i];
                    (Some(i), &u.borg, &u.colour, 0)
                }
                Page::Crystals => {
                    let (id, col, n) = &s.crystals[position];
                    (None, id, col, *n as usize)
                }
            };
            let &(tribe, ranks) = game.index.collection.get(id).context("Missing garage rank")?;
            let tribe = usize::from(tribe);
            if self.tribe.is_some_and(|t| t != tribe) {
                continue;
            }
            let colour = COLOURS
                .iter()
                .position(|&c| c == colour)
                .context("Unknown colour")?;
            let number = numbers
                .get(id.as_str())
                .and_then(toml::Value::as_integer)
                .unwrap_or(0) as usize;
            let name = if unit.is_some() {
                game.index.entries[id].name.clone()
            } else {
                let colour_letter = collection::translation(game, "crystal_letters", colour)?;
                let part_letter = collection::translation(game, "crystal_letters", 15 + part)?;
                format!("{prefix}{colour_letter}{number:03}{part_letter}")
            };
            let key = name.replace('・', "!").replace('ー', "#");
            let (level, exp, cost) = unit.map_or((0, 0, 0), |i| {
                let u = &s.units[i];
                (u.level + 1, u.experience, u.cost)
            });
            self.rows.push(Row {
                position,
                unit,
                colour,
                tribe,
                rarity: ranks[colour] as usize,
                name,
                key,
                level,
                exp,
                cost,
                number,
                part,
            });
        }
        self.sort_rows();
        Ok(())
    }
    fn sort_rows(&mut self) {
        self.rows.sort_unstable_by(|a, b| {
            for &(field, reverse) in &self.order {
                let cmp = a.compare(b, field);
                if !cmp.is_eq() {
                    return if reverse { cmp.reverse() } else { cmp };
                }
            }
            a.position.cmp(&b.position)
        });
        self.clamp();
    }
    fn choose_order(&mut self, index: usize) {
        let next = ORDER[if self.page == Page::Crystals {
            [1, 2, 4][index]
        } else {
            index
        }];
        if self.order[0].0 == next.0 {
            self.order[0].1 = !self.order[0].1;
        } else {
            self.order.rotate_right(1);
            self.order[0] = next;
        }
        self.sort_rows();
    }
    fn clamp(&mut self) {
        let lines = self.page.lines();
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        self.first = self
            .first
            .min(self.rows.len().saturating_sub(lines))
            .clamp(self.cursor.saturating_sub(lines - 1), self.cursor);
    }
    fn navigate(&mut self, b: u32) -> bool {
        let count = self.rows.len();
        if count < 2 {
            return false;
        }
        let n = self.page.lines();
        let old = self.cursor;
        if b & DOWN != 0 {
            self.cursor = wrap(old, 1, count);
        } else if b & UP != 0 {
            self.cursor = wrap(old, -1, count);
        } else if b & RIGHT != 0 {
            self.cursor = if old == count - 1 { 0 } else { old + n };
            self.first += n;
        } else if b & LEFT != 0 {
            self.cursor = if old == 0 {
                count - 1
            } else {
                old.saturating_sub(n)
            };
            self.first = self.first.saturating_sub(n);
        }
        self.clamp();
        old != self.cursor
    }
    fn current(&self) -> Option<&Row> {
        self.rows.get(self.cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn sort_filter_and_pick_keep_instance_identity() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut stock = Campaign::new(&game, 7)?.stock;
        stock.units.push(stock.units[1].clone());
        stock.box_ids.push(3);
        stock.units[3].level = 2;
        stock.units[3].experience = 36;
        stock.units[3].colour = "gold".into();
        let mut list = List::new(Page::Roster);
        list.fill(&game, &stock)?;
        let original = stock.clone();
        list.choose_order(0);
        let best = list.current().unwrap();
        assert_eq!(best.unit, Some(3));
        let tribe = best.tribe;
        assert_eq!(
            best.rarity,
            game.index.borg(&stock.units[3].borg)?.rarity["gold"] as usize
        );
        list.choose_order(0);
        assert_eq!(list.rows.last().unwrap().unit, Some(3));
        list.tribe = Some(tribe);
        list.fill(&game, &stock)?;
        assert!(list.rows.iter().all(|row| row.tribe == tribe));
        assert!(list.rows.len() >= 2 && list.rows.len() < 4);
        list.tribe = Some(99);
        list.fill(&game, &stock)?;
        assert!(list.current().is_none() && !list.navigate(RIGHT));
        let mut hand = Hand::default();
        assert!(hand.take(&stock, 3));
        assert!(hand.input(&mut stock, CIRCLE));
        assert_eq!(stock, original);
        assert!(hand.take(&stock, 3));
        assert!(hand.input(&mut stock, LEFT) && hand.input(&mut stock, CROSS));
        assert_eq!(stock.slots(), [3, 0]);
        assert_eq!(stock.units[1].experience, 0);
        assert!(!hand.take(&stock, 3));
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn last_page_and_full_warehouse_do_not_damage_forces() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let mut s = Campaign::new(&game, 9)?.stock;
        for i in 0..2000 {
            s.stored.push(s.units.len());
            s.units.push(s.units[i % 3].clone());
        }
        let mut list = List::new(Page::Warehouse);
        list.fill(&game, &s)?;
        assert!(list.navigate(UP));
        assert_eq!((list.first, list.cursor), (1987, 1999));
        assert!(list.navigate(RIGHT));
        assert_eq!((list.first, list.cursor), (0, 0));
        list.choose_order(3);
        let row = list.current().unwrap();
        assert_eq!(row.cost, 300);
        assert_eq!(s.stored[row.position], row.unit.unwrap());
        assert!(!s.store_assigned(0));
        assert_eq!(s.slots(), [0]);
        assert!(s.transfer(true, row.position));
        assert!(s.store_assigned(0));
        assert_eq!(s.stored.len(), 2000);
        assert!(s.slots().is_empty());
        Ok(())
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capture(game: &Game, desk: &Desk, c: &Campaign, ui: &mut Ui) -> Result<()> {
    let mut stock = c.stock.clone();
    for i in 0..36 {
        let mut unit = stock.units[i % 3].clone();
        unit.colour = COLOURS[i % 6].into();
        unit.level = i % 10;
        unit.experience = i as u32 * 3;
        let target = if i < 18 {
            &mut stock.box_ids
        } else {
            &mut stock.stored
        };
        target.push(stock.units.len());
        stock.units.push(unit);
        let id = ["pl0006", "pl0007", "pl000a", "pl0504"][i % 4].parse()?;
        stock.push_crystal((id, COLOURS[i % 6].into(), (i % 2 + 1) as u32));
    }
    for page in [Page::Roster, Page::Warehouse, Page::Crystals] {
        let mut list = List::new(page);
        list.fill(game, &stock)?;
        let mut view = View::new(&desk.font);
        for step in 0..4 {
            list.by_tribe = step == 1;
            if step == 1 {
                list.navigate(RIGHT);
            }
            ui.begin();
            view.draw(game, desk, &stock, &list, ui);
            if step == 2 {
                Popup::sort(page == Page::Crystals).draw(&desk.deck, ui, 60, 25);
            } else if step == 3 {
                let popup = match page {
                    Page::Roster => Popup::tribes(None),
                    Page::Warehouse => Popup::stored(game, &stock, list.current().unwrap().unit.unwrap()),
                    Page::Crystals => Popup::crystal(),
                };
                popup.draw(&desk.deck, ui, 60, 25);
            }
            screenshot(ui, &format!("list-{}-{step}.ppm", page as usize))?;
            ui.finish();
        }
    }
    Ok(())
}

// Cache text only for the visible rows; a full warehouse has 2,000
// separate instances. Rows may share names, ink changes with selection.
struct View<'a> {
    font: &'a TextFile,
    names: BTreeMap<(usize, usize), Letters>,
    panel: Option<(usize, [(Letters, f32); 2])>,
    age: u32,
    picker: Option<usize>,
    picked: usize,
}
impl<'a> View<'a> {
    fn new(font: &'a TextFile) -> Self {
        Self {
            font,
            panel: None,
            names: Default::default(),
            age: 0,
            picker: None,
            picked: 0,
        }
    }
    fn draw(&mut self, game: &Game, desk: &Desk, stock: &Stock, list: &List, ui: &mut Ui) {
        let deck = &desk.deck;
        let page = list.page as usize;
        let crystal = list.page == Page::Crystals;
        let camera = projection();
        let left = screen::held(camera, -1.);
        let right = screen::held(camera, 1.);
        let at = |x, y, z| place(Vec3::new(x, y, z));
        let label = |id, look, x, y, z| deck.draw(id, look, at(x, y, z), left, false);
        let stat = |id, look, x, y, z| deck.draw(id, look, at(x, y, z), right, false);
        ui.overlay([0, 45, 87, 255]);
        deck.draw(77, page, at(0., 0., -433.), camera, false);
        screen::clear_depth();
        if list.page == Page::Roster {
            deck.draw(78, 0, at(-33., 74.8, -335.), camera, false);
            label(79, 0, -45., 71., -334.6);
            for x in [-97.5, 96.] {
                deck.draw(
                    133,
                    0,
                    at(x, 74.6, -334.6)
                        * Affine3A::from_rotation_z((-2.8125f32 * self.age as f32).to_radians()),
                    if x < 0. { left } else { right },
                    false,
                );
            }
            stat(134, 0, 97., 74.5, -334.2);
        } else {
            deck.draw(153, page, at(-37.3, 91.5, -348.3), camera, true);
            label(154, page, -49.6, 74.2, -336.);
            label(155 + page, page, -42.5, 74.2, -334.6);
            label(158, 0, -85.25, 73.5, -332.4);
            label(159, 0, -14.5, 73.5, -332.4);
            if self.age % 72 < 49 {
                label(160, 0, -93.75, 74.2, -334.6);
                deck.draw(
                    160,
                    0,
                    at(-5.45, 74.2, -334.6) * Affine3A::from_rotation_z(std::f32::consts::PI),
                    left,
                    false,
                );
            }
        }
        deck.draw(80, page, at(0., 61.5, -364.), camera, false);
        label(if crystal { 107 } else { 106 }, page, -69., 59.5, -360.);
        stat(
            if list.by_tribe {
                82
            } else if crystal {
                83
            } else {
                81
            },
            page,
            71.,
            59.5,
            -360.,
        );
        deck.draw(
            list.tribe.map_or(166, |n| 57 + n),
            page,
            at(26., 68.5, -334.6) * Affine3A::from_scale(Vec3::splat(0.9)),
            right,
            false,
        );
        stat(165, page, 78.4, 68.76, -334.6);
        let count = list.rows.len().to_string();
        for (i, d) in count.bytes().rev().enumerate() {
            stat(
                164,
                page * 10 + (d - b'0') as usize,
                70.5 - i as f32 * 5.5,
                69.3,
                -334.6,
            );
        }
        let visible = &list.rows[list.first..(list.first + list.page.lines()).min(list.rows.len())];
        self.names
            .retain(|&(id, _), _| visible.iter().any(|e| e.position == id));
        for i in 0..list.page.lines() {
            let y = 47.5 - i as f32 * 10.;
            deck.draw(84, page, at(2.6, y, -365.), camera, false);
            let Some(e) = visible.get(i) else { continue };
            let chosen = i + list.first == list.cursor;
            if chosen {
                deck.draw(85, 0, at(0., y - 0.5, -364.8), camera, false);
            }
            let look = if chosen { 4 } else { page };
            let edited = e
                .unit
                .and_then(|index| stock.units[index].story_level)
                .filter(|_| desk.tools.editor);
            if edited.is_some() {
                ui.menu_word(476., 140. + 27.82 * i as f32, "E");
            }
            let size = if chosen { 1.1 } else { 1. };
            let depth = if chosen { 0.3 } else { 0. };
            let scale = Affine3A::from_scale(Vec3::splat(size));
            let mark =
                |side, id, n, x, dy| deck.draw(id, n, at(x, y + dy, -364.9 + depth) * scale, side, false);
            mark(left, 87, look, -104., -1.2);
            if stock.is_new(e.pick()) {
                mark(left, 86, 0, -83.98, -0.5);
            }
            if e.colour != 0 {
                mark(left, 136 + e.colour, 0, if crystal { 33.5 } else { 12. }, 0.);
            }
            let digits = |side, x: f32, y, text: String| {
                for (j, n) in text.bytes().enumerate() {
                    if n.is_ascii_digit() {
                        deck.draw(
                            89,
                            (n - b'0') as usize + 10 * page,
                            at(x + j as f32 * 4.5, y, -364.7 + depth) * scale,
                            side,
                            false,
                        );
                    }
                }
            };
            digits(left, -117.2, y - 0.5, format!("{:04}", list.first + i + 1));
            if list.by_tribe {
                mark(right, 57 + e.tribe, look, 70., 0.1);
            } else {
                mark(
                    right,
                    146 - e.rarity.min(4),
                    0,
                    if crystal { 70. } else { 99.74 },
                    0.,
                );
                if !crystal {
                    let level = edited.map_or(e.level, |level| level + 1);
                    digits(right, 31., y, format!("{:4}", e.cost));
                    digits(
                        right,
                        if level < 10 { 67.91 } else { 65.66 },
                        y,
                        level.to_string(),
                    );
                }
            }
            // The space after the row number is reserved for NEW. A copy
            // already on the wheel is indicated only by its name colour.
            let in_force = e.unit.is_some_and(|n| stock.slots().contains(&n));
            let ink = if in_force {
                41
            } else if chosen {
                40
            } else {
                39 - page
            };
            let name = self.names.entry((e.position, ink)).or_insert_with(|| {
                Letters::garage(
                    self.font,
                    &self.font.write(&e.name),
                    game.library.letter_width,
                    ink,
                )
            });
            let z = 364.7 - depth;
            let centre = left.project_point3(Vec3::new(-69.37, y, -z));
            let unit = 272. * camera.y_axis.y / z * size;
            let half = 12. * 0.3366667 * unit;
            name.draw(
                usize::MAX,
                [480. * (1. + centre.x) - half, 272. * (1. - centre.y) - half],
                0.3366667 * unit,
                6. * unit,
            );
        }
        if crystal {
            deck.draw(163, 0, at(0., -54.5, -315.2), camera, false);
        }
        if crystal && let Some(row) = list.current() {
            if self.panel.as_ref().is_none_or(|(pos, _)| *pos != row.position) {
                let (id, _, _) = &stock.crystals[row.position];
                let needed = game
                    .table("borg_recipes")
                    .ok()
                    .and_then(|t| t.values.get(id.as_str()))
                    .and_then(|r| r.get("parts"))
                    .and_then(toml::Value::as_integer)
                    .unwrap_or_default();
                let sentence = |n, arg: &str| {
                    let line = collection::translation(game, "crystal_panel", n)
                        .unwrap_or_default()
                        .replacen("%s", arg, 1);
                    let tokens = self.font.write(&line);
                    let columns = crate::render::letters::width(&tokens, game.library.letter_width);
                    let advance = 24.15f32.min(438. / columns.max(1.));
                    (
                        Letters::garage(self.font, &tokens, game.library.letter_width, 42),
                        advance,
                    )
                };
                self.panel = Some((
                    row.position,
                    [
                        sentence(0, &needed.to_string()),
                        sentence(1, &game.index.entries[id].name),
                    ],
                ));
            }
            if let Some((_, lines)) = &self.panel {
                // Piece 163 spans y=407..489. The two authored baselines
                // are nine units apart at z=-315.1, or 29 screen pixels.
                for (i, (line, advance)) in lines.iter().enumerate() {
                    line.draw(usize::MAX, [250., 420. + 29. * i as f32], 1.07, *advance);
                }
            }
        }
        if list.rows.len() >= 14 && self.age % 72 < 49 {
            if list.first > 0 {
                deck.draw(147, 0, at(0., 42., -267.), camera, false);
            }
            if list.first + list.page.lines() < list.rows.len() {
                deck.draw(
                    147,
                    0,
                    at(0., if crystal { -34. } else { -54. }, -267.)
                        * Affine3A::from_rotation_z(std::f32::consts::PI),
                    camera,
                    false,
                );
            }
        }
        if let Some(colour) = self.picker {
            desk.hints(ui, -1, self.age as usize, false);
            ui.menu_word(27., 517., if self.picked == 0 { "Borg Picker" } else { "Added" });
            if self.picked > 0 {
                ui.menu_word(102., 517., &self.picked.to_string());
            }
            ui.menu_word(182., 517., &format!("L / R    {}", COLOURS[colour]));
            ui.prompt(441., 517., CROSS, "Add to warehouse");
            ui.prompt(797., 517., CIRCLE, "Back");
            self.age = self.age.wrapping_add(1);
            return;
        }
        desk.hints(ui, page as i32, self.age as usize, false);
        if desk.tools.picker && list.page == Page::Warehouse {
            ui.prompt(36., 517., SELECT, "Picker");
        } else {
            ui.prompt(36., 517., START, "Columns");
        }
        match list.page {
            Page::Roster => ui.prompt(746., 517., CIRCLE, "Back"),
            Page::Warehouse => ui.prompt(781., 517., SQUARE, "Retrieve"),
            Page::Crystals => ui.prompt(781., 517., SELECT, "Box"),
        }
        self.age = self.age.wrapping_add(1);
    }
}

impl Desk {
    pub(super) fn picker(
        &self,
        game: &Game,
        s: &mut Stock,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        let catalogue = Stock::catalogue(game)?;
        let mut list = List::new(Page::Warehouse);
        list.fill(game, &catalogue)?;
        let mut view = View::new(&self.font);
        view.picker = Some(0);
        let mut repeat = Repeat::default();
        Fade::Black(16).enter(ui, |ui, _| {
            view.draw(game, self, &catalogue, &list, ui);
            Ok(())
        })?;
        loop {
            pad.read();
            let b = pad.pressed | repeat.read(pad);
            if b & QUIT != 0 {
                return Ok(false);
            }
            if b & CIRCLE != 0 {
                Fade::Black(16).leave(ui, |ui, _| {
                    view.draw(game, self, &catalogue, &list, ui);
                    Ok(())
                })?;
                return Ok(true);
            }
            let old = list.cursor;
            let moved = list.navigate(b);
            let change = i32::from(b & R != 0) - i32::from(b & L != 0);
            if moved || change != 0 {
                let prior = &mut list.rows[old];
                let unit = &catalogue.units[prior.unit.unwrap()];
                prior.cost = unit.cost;
                prior.colour = 0;
                prior.rarity = game.index.collection[&unit.borg].1[0].into();
                let row = &mut list.rows[list.cursor];
                let id = &catalogue.units[row.unit.unwrap()].borg;
                let data = game.index.borg(id)?;
                let mut colour = if moved { 0 } else { view.picker.unwrap() };
                if change != 0 {
                    for _ in COLOURS {
                        colour = wrap(colour, change, COLOURS.len());
                        if data.energy_cost.contains_key(COLOURS[colour])
                            && data.health_at(COLOURS[colour], 0).is_some()
                        {
                            break;
                        }
                    }
                }
                view.picker = Some(colour);
                row.colour = colour;
                row.cost = *data
                    .energy_cost
                    .get(COLOURS[colour])
                    .context("Missing variant cost")?;
                row.rarity = game.index.collection[id].1[colour].into();
                audio.sound(119);
            }
            if pad.pressed & CROSS != 0 {
                let row = &list.rows[list.cursor];
                let id = &catalogue.units[row.unit.unwrap()].borg;
                let added = s.pick_copy(game, id, COLOURS[row.colour])?;
                view.picked += usize::from(added);
                audio.sound(if added { 122 } else { 125 });
            }
            ui.begin();
            view.draw(game, self, &catalogue, &list, ui);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if preview_capture() {
                screenshot(ui, "borg-picker.ppm")?;
            }
            ui.finish();
        }
    }

    pub(super) fn browse(
        &self,
        game: &Game,
        c: &mut Campaign,
        h: &mut Hand,
        mut page: Page,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<bool> {
        let mut view = View::new(&self.font);
        let s = &mut c.stock;
        let mut stick_ready = false;
        'pages: loop {
            let mut list = List::new(page);
            if let Some(order) = h.list_order {
                list.order = order.0;
            }
            list.fill(game, s)?;
            view.names.clear();
            view.panel = None;
            let mut repeat = Repeat::default();
            let fade = |view: &mut View, list: &List, s: &Stock, ui: &mut Ui, leaving| {
                Fade::Black(30).play(ui, leaving, |ui, _| {
                    view.draw(game, self, s, list, ui);
                    Ok(())
                })
            };
            fade(&mut view, &list, s, ui, false)?;
            loop {
                pad.read();
                let b = pad.pressed | repeat.read(pad);
                if b & QUIT != 0 {
                    return Ok(false);
                }
                if b & CIRCLE != 0 {
                    audio.sound(123);
                    fade(&mut view, &list, s, ui, true)?;
                    return Ok(true);
                }
                if self.tools.picker && page == Page::Warehouse && b & SELECT != 0 {
                    fade(&mut view, &list, s, ui, true)?;
                    if !self.picker(game, s, pad, ui, audio)? {
                        return Ok(false);
                    }
                    list.fill(game, s)?;
                    fade(&mut view, &list, s, ui, false)?;
                    repeat = Repeat::default();
                    continue;
                }
                if b & (L | R | SELECT) != 0 && page != Page::Roster {
                    audio.sound(119);
                    fade(&mut view, &list, s, ui, true)?;
                    let Some(next) = page.next(b & L != 0) else {
                        return Ok(true);
                    };
                    page = next;
                    continue 'pages;
                }
                let up = stick_ready && pad.look[1] < 55;
                let down = stick_ready && pad.look[1] > 201;
                if (95..=161).contains(&pad.look[1]) {
                    stick_ready = true;
                }
                if up || down {
                    stick_ready = false;
                }
                if list.navigate(b) {
                    audio.sound(119);
                }
                if b & START != 0 {
                    list.by_tribe = !list.by_tribe;
                    audio.sound(369);
                }
                if down || page != Page::Warehouse && b & SQUARE != 0 {
                    audio.sound(122);
                    let crystal = page == Page::Crystals;
                    match Popup::sort(crystal).pick(&self.deck, pad, ui, audio, |ui| {
                        view.draw(game, self, s, &list, ui)
                    }) {
                        Choice::Back => (),
                        Choice::Quit => return Ok(false),
                        Choice::Pick(n) if n == if crystal { 3 } else { 6 } => {
                            match Popup::tribes(list.tribe).pick(&self.deck, pad, ui, audio, |ui| {
                                view.draw(game, self, s, &list, ui)
                            }) {
                                Choice::Pick(n) => {
                                    list.tribe = n.checked_sub(1);
                                    list.cursor = 0;
                                    list.first = 0;
                                    list.fill(game, s)?;
                                }
                                Choice::Back => (),
                                Choice::Quit => return Ok(false),
                            }
                        }
                        Choice::Pick(n) => {
                            list.choose_order(n);
                            h.list_order = Some(SortOrder(list.order));
                        }
                    }
                } else if up || b & (CROSS | SQUARE | TRIANGLE) != 0 {
                    let Some(row) = list.current() else {
                        audio.sound(125);
                        continue;
                    };
                    let (position, unit) = (row.position, row.unit);
                    if up
                        || b & TRIANGLE != 0
                        || page != Page::Roster
                        || unit.is_some_and(|i| !s.slots().contains(&i))
                    {
                        s.inspected(row.pick());
                    }
                    if up || b & TRIANGLE != 0 {
                        audio.sound(122);
                        fade(&mut view, &list, s, ui, true)?;
                        let stayed = if let Some(id) = unit {
                            collection::sheet::inspect(
                                game,
                                s,
                                id,
                                pad,
                                ui,
                                audio,
                                &self.font,
                                self.tools.editor,
                            )?
                        } else {
                            collection::sheet::inspect_crystal(game, s, position, pad, ui, audio)?
                        };
                        if !stayed {
                            return Ok(false);
                        }
                        fade(&mut view, &list, s, ui, false)?;
                    } else if page == Page::Roster {
                        if h.take(s, unit.unwrap()) {
                            audio.sound(122);
                            fade(&mut view, &list, s, ui, true)?;
                            return Ok(true);
                        }
                        audio.sound(125);
                    } else {
                        let choice = if b & SQUARE != 0 {
                            Choice::Pick(0)
                        } else {
                            let menu = if let Some(id) = unit {
                                Popup::stored(game, s, id)
                            } else {
                                Popup::crystal()
                            };
                            audio.sound(122);
                            menu.pick(&self.deck, pad, ui, audio, |ui| {
                                view.draw(game, self, s, &list, ui)
                            })
                        };
                        match choice {
                            Choice::Back => continue,
                            Choice::Quit => return Ok(false),
                            Choice::Pick(0) if page == Page::Warehouse => {
                                if !s.transfer(true, position) {
                                    audio.sound(125);
                                    continue;
                                }
                                audio.sound(122);
                            }
                            _ => {
                                match Popup::discard(unit.is_none(), 0).pick(
                                    &self.deck,
                                    pad,
                                    ui,
                                    audio,
                                    |ui| view.draw(game, self, s, &list, ui),
                                ) {
                                    Choice::Quit => return Ok(false),
                                    Choice::Pick(0) => {
                                        if let Some(id) = unit {
                                            s.discard(game, id);
                                        } else {
                                            s.remove_crystal(position);
                                        }
                                    }
                                    _ => continue,
                                }
                            }
                        }
                        view.names.clear();
                        view.panel = None;
                        list.fill(game, s)?;
                        h.clamp(s);
                    }
                }
                ui.begin();
                view.draw(game, self, s, &list, ui);
                ui.finish();
            }
        }
    }
}
