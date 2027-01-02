//! Player and force names share the disc's 15 by 7 keyboard. Keep the
//! draft separate until Start, including when reopening an older save.
use super::*;
use crate::render::{letters::Letters, screen::Pieces};
use glam::Vec2;
use serde::Deserialize;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Player,
    Force,
}

#[derive(Deserialize)]
struct Part {
    piece: usize,
    place: [f32; 3],
}

#[derive(Deserialize)]
struct Cursor {
    piece: usize,
    place: [f32; 3],
    columns: [f32; 15],
    rows: [f32; 7],
}

#[derive(Deserialize)]
struct Title {
    title: usize,
    prompt: usize,
    most_letters: usize,
}

#[derive(Deserialize)]
struct Kinds {
    player: Title,
    force: Title,
}
#[derive(Deserialize)]
struct Stars {
    piece: usize,
    places: Vec<[f32; 3]>,
}
#[derive(Deserialize)]
struct Layout {
    parts: Vec<Part>,
    pages: Vec<Vec<Part>>,
    stars: Stars,
    title_place: [f32; 3],
    kinds: Kinds,
    cursor: Cursor,
    caption: Part,
    ticks: u32,
    far: f32,
    turn: f32,
}

struct Keys {
    layout: Layout,
    pages: Vec<Vec<char>>,
    kind: Kind,
    page: usize,
    col: usize,
    row: usize,
    name: Vec<char>,
    caret: usize,
    beat: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Letter(usize, usize),
    Caret(usize),
    Button(u32),
}

const ACTIONS: [(u32, &str); 6] = [
    (L, "Left"),
    (R, "Right"),
    (SQUARE, "Erase"),
    (TRIANGLE, "Page"),
    (CIRCLE, "Cancel"),
    (START, "OK"),
];

fn camera() -> Mat4 {
    opengl::perspective(30f32.to_radians(), ASPECT, 1., 4000.)
}

impl Keys {
    fn load(game: &Game, kind: Kind, name: &str) -> Result<Self> {
        let layout: Layout = game.table("name_entry")?.values.clone().try_into()?;
        let mut pages = Vec::new();
        for row in 0..game.table("name_letters")?.rows.len() {
            let page: Vec<_> = collection::translation(game, "name_letters", row)?
                .chars()
                .collect();
            ensure!(page.len() == 105, "Keyboard page {row}: {} letters", page.len());
            pages.push(page);
        }
        // PAL has a second page for French. English repeats the first
        // table and has no lettering on the second mesh.
        if pages.len() > 1 && pages.iter().all(|p| p == &pages[0]) {
            pages.truncate(1);
        }
        ensure!(
            !pages.is_empty() && pages.len() <= layout.pages.len(),
            "Keyboard pages"
        );
        Ok(Self {
            layout,
            pages,
            kind,
            page: 0,
            row: 0,
            col: 0,
            name: name.chars().collect(),
            caret: name.chars().count(),
            beat: 0,
        })
    }
    fn title(&self) -> &Title {
        match self.kind {
            Kind::Player => &self.layout.kinds.player,
            Kind::Force => &self.layout.kinds.force,
        }
    }
    fn selected(&self) -> char {
        self.pages[self.page][15 * self.row + self.col]
    }
    fn action(&self, index: usize) -> (u32, &'static str) {
        match ACTIONS[index] {
            (TRIANGLE, _) if self.pages.len() == 1 => (CROSS, "Type"),
            action => action,
        }
    }
    fn centre(&self, col: usize, row: usize) -> Vec2 {
        let c = &self.layout.cursor;
        let v = camera().project_point3(Vec3::new(c.columns[col], c.rows[row], c.place[2]));
        Vec2::new(480. * (1. + v.x), 272. * (1. - v.y))
    }
    fn spacing(&self) -> f32 {
        let width = match self.kind {
            Kind::Player => 254.,
            Kind::Force => 412.,
        };
        (width / self.name.len().max(1) as f32).min(30.)
    }
    fn left(&self) -> f32 {
        480. - self.spacing() * self.name.len() as f32 / 2.
    }
    fn hit(&self, p: Vec2) -> Option<Key> {
        if (416. ..=460.).contains(&p.y) && (174. ..786.).contains(&p.x) {
            return Some(Key::Button(self.action(((p.x - 174.) / 102.) as usize).0));
        }
        if (104. ..=150.).contains(&p.y) && (260. ..=700.).contains(&p.x) {
            return Some(Key::Caret(
                (((p.x - self.left()) / self.spacing()).round() as usize).min(self.name.len()),
            ));
        }
        let corner = self.centre(0, 0);
        let row = ((p.y - corner.y) / (self.centre(0, 1).y - corner.y))
            .round()
            .clamp(0., 6.) as usize;
        (0..15)
            .find(|&col| (self.centre(col, row) - p).abs().max_element() <= 18.)
            .map(|col| Key::Letter(col, row))
    }
    fn press(&mut self, button: u32) -> i64 {
        self.beat = 0;
        match button {
            CROSS
                if self.name.len() < self.title().most_letters
                    && self.name.iter().map(|ch| ch.len_utf8()).sum::<usize>()
                        + self.selected().len_utf8()
                        <= 64 =>
            {
                self.name.insert(self.caret, self.selected());
                self.caret += 1;
                return 122;
            }
            SQUARE if self.caret > 0 => {
                self.caret -= 1;
                self.name.remove(self.caret);
                return 123;
            }
            L if self.caret > 0 => self.caret -= 1,
            R if self.caret < self.name.len() => self.caret += 1,
            TRIANGLE => {
                let next = (self.page + 1) % self.pages.len();
                if self.pages[next] == self.pages[self.page] {
                    return 125;
                }
                self.page = next;
            }
            LEFT => self.col = wrap(self.col, -1, 15),
            RIGHT => self.col = wrap(self.col, 1, 15),
            UP => self.row = wrap(self.row, -1, 7),
            DOWN => self.row = wrap(self.row, 1, 7),
            _ => return 125,
        }
        119
    }
}

pub(super) struct Art {
    pieces: Pieces,
    triggers: Pieces,
    font: capsule_model::text::TextFile,
    written: Option<(String, Letters)>,
    highlight: Option<(char, Letters)>,
}
impl Art {
    pub(super) fn frames(id: usize) -> usize {
        match id {
            4 | 28 => 10,
            0..=7 | 24..=27 => 1,
            _ => 0,
        }
    }
    fn load(game: &Game, ui: &mut Ui) -> Result<Self> {
        let pieces = Pieces::new(Destination::Keyboard.load(game, ui)?, Self::frames);
        let mut archive = crate::render::screen::selected_scene(
            &game.library,
            Destination::Editor.name(),
            &[158, 159].into_iter().collect(),
        )?;
        // The trigger shell is behind its letter.
        archive.model.meshes.sort_by_key(|m| std::cmp::Reverse(m.joint));
        let triggers = Pieces::new(archive, |id| usize::from(matches!(id, 158 | 159)));
        Ok(Self {
            pieces,
            triggers,
            font: collection::text_file(game, "msg00.mdt")?,
            written: None,
            highlight: None,
        })
    }
    fn draw(&mut self, game: &Game, k: &Keys, ui: &mut Ui, age: u32, slide: f32, accepted: Option<u32>) {
        let layout = &k.layout;
        let title = k.title();
        let shift = Vec3::Y * (layout.far * slide);
        let rotation = layout.turn.to_radians() * age as f32;
        let put = |id, point: [f32; 3], angle| {
            let place =
                Affine3A::from_translation(Vec3::from(point) + shift) * Affine3A::from_rotation_z(angle);
            self.pieces.draw(id, 0, place, camera(), false);
        };
        ui.overlay([12, 27, 51, 255]);
        for part in &layout.parts {
            if part.piece == 7 {
                // The original plate spanned four controls. Keep the
                // rounded ends and extend the middle across all six.
                let p = Vec3::from(part.place) + shift + Vec3::Y * 18.;
                for offset in [-228., 228.] {
                    self.pieces.draw(
                        7,
                        0,
                        Affine3A::from_translation(p + Vec3::X * offset),
                        camera(),
                        false,
                    );
                }
            } else if part.piece != 8 {
                put(part.piece, part.place, 0.);
            }
        }
        put(title.title, layout.title_place, 0.);
        for (n, &place) in layout.stars.places.iter().enumerate() {
            put(layout.stars.piece, place, rotation + n as f32 * 1.7);
        }
        for part in &layout.pages[k.page] {
            if part.piece >= 24 {
                put(part.piece, part.place, 0.);
            }
        }
        let c = &layout.cursor;
        put(c.piece, [c.columns[k.col], c.rows[k.row], c.place[2]], rotation);
        let elapsed = accepted.unwrap_or_default();
        if elapsed >= 30 || elapsed / 4 % 2 == 0 {
            let opacity = (46u32.saturating_sub(elapsed) as f32 / 16.).min(1.);
            let place = Affine3A::from_translation(Vec3::new(0., 295., -2494.) + shift);
            self.pieces.paint(
                title.prompt,
                (age / 15 % 10) as usize,
                place,
                camera(),
                false,
                [1., 1., 1., opacity],
            );
        }
        if slide != 0. {
            return;
        }
        let caption = &layout.caption;
        let pulse = 1. + 0.15 * (age as f32 * std::f32::consts::PI / 32.).sin();
        let place =
            Affine3A::from_translation(caption.place.into()) * Affine3A::from_scale(Vec3::splat(pulse));
        self.pieces.draw(caption.piece, 0, place, camera(), false);
        let ch = k.selected();
        if self.highlight.as_ref().is_none_or(|(old, _)| *old != ch) {
            self.highlight = Some((ch, collection::letters(game, &self.font, &ch.to_string(), 6)));
        }
        let at = k.centre(k.col, k.row) - Vec2::new(11., 17.);
        self.highlight.as_ref().unwrap().1.draw(1, at.into(), 1.5, 22.);
        if self
            .written
            .as_ref()
            .is_none_or(|(old, _)| !old.chars().eq(k.name.iter().copied()))
        {
            let text: String = k.name.iter().collect();
            let letters = collection::letters(game, &self.font, &text, 5);
            self.written = Some((text, letters));
        }
        let spacing = k.spacing();
        let x = k.left();
        self.written.as_ref().unwrap().1.draw(
            usize::MAX,
            [x, 111.],
            (spacing / 20.).min(1.25),
            spacing / game.library.letter_width,
        );
        if k.beat < 20 && accepted.is_none() {
            ui.rect([x + k.caret as f32 * spacing - 3., 112., 3., 28.], BLUE);
        }
        for i in 0..ACTIONS.len() {
            let (button, text) = k.action(i);
            let x = 225. + 102. * i as f32;
            match button {
                L | R => {
                    let rect = opengl::orthographic(0., 960., 544., 0., -10., 10.);
                    let pose = Affine3A::from_translation(Vec3::new(x - 21., 440., 0.))
                        * Affine3A::from_scale(Vec3::new(2.45, -2.45, 1.));
                    self.triggers
                        .draw(if button == L { 158 } else { 159 }, 0, pose, rect, false);
                    ui.centred(x + 17., 426., 23., text, WHITE);
                }
                START => {
                    ui.rounded([x - 47., 425., 54., 26.], 13., [18, 15, 28, 255]);
                    ui.rounded([x - 45., 427., 50., 22.], 11., [243, 243, 246, 255]);
                    ui.centred(x - 20., 428., 18., "START", [18, 15, 28, 255]);
                    ui.centred(x + 24., 426., 23., text, WHITE);
                }
                _ => {
                    ui.pad_symbol(x - 31., 438., button, 27.);
                    ui.centred(x + 10., 426., 23., text, WHITE);
                }
            }
        }
    }
}

pub(super) fn edit(
    game: &Game,
    name: &mut String,
    kind: Kind,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
) -> Result<Option<bool>> {
    edit_to(game, name, kind, pad, ui, audio, Fade::Black(32))
}

pub(super) fn edit_to(
    game: &Game,
    name: &mut String,
    kind: Kind,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    next: Fade,
) -> Result<Option<bool>> {
    let mut keys = Keys::load(game, kind, name)?;
    let mut art = Art::load(game, ui)?;
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("players") {
        for page in 0..keys.pages.len() {
            keys.page = page;
            ui.begin();
            art.draw(game, &keys, ui, 32, 0., None);
            screenshot(ui, &format!("keyboard-page-{page}.ppm"))?;
            ui.finish();
        }
        keys.page = 0;
    }
    let mut repeat = Repeat::default();
    let mut touch = None;
    let mut age = 0;
    let ticks = keys.layout.ticks;
    let mut show = |keys: &Keys, offset: f32, accepted: Option<u32>, shade: Option<[u8; 4]>| -> Result<()> {
        ui.begin();
        art.draw(game, keys, ui, age, offset, accepted);
        capture(
            ui,
            match kind {
                Kind::Player => "keyboard-player",
                Kind::Force => "keyboard-force",
            },
            age == ticks,
        )?;
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if accepted == Some(0) && std::env::var_os("CAPSULE_CAPTURE").is_some() {
            screenshot(ui, &format!("keyboard-accepted-{}.ppm", keys.page))?;
        }
        if let Some(shade) = shade {
            ui.veil(shade);
        }
        ui.finish();
        age += 1;
        Ok(())
    };
    for tick in 0..ticks {
        show(
            &keys,
            1. - story::eased(tick, ticks),
            None,
            Some(Fade::Black(ticks).colour(tick, false)),
        )?;
    }
    let accepted = loop {
        show(&keys, 0., None, None)?;
        keys.beat = (keys.beat + 1) % 31;
        pad.read();
        let mut b = pad.pressed | repeat.read(pad);
        let mut point = [0.; 2];
        if b != 0 {
            touch = None;
        } else if unsafe { desk::menu_pointer(point.as_mut_ptr()) } != 0 {
            touch = keys.hit(point.into());
            if let Some(Key::Letter(col, row)) = touch {
                keys.col = col;
                keys.row = row;
            }
        } else if let Some(key) = touch.take() {
            match key {
                Key::Letter(..) => b = CROSS,
                Key::Caret(n) => {
                    keys.caret = n;
                    keys.beat = 0;
                }
                Key::Button(button) => b = button,
            }
        }
        if b & QUIT != 0 {
            return Ok(None);
        }
        if b & CIRCLE != 0 {
            audio.sound(123);
            break false;
        }
        if b & START != 0 && keys.name.iter().any(|ch| !ch.is_whitespace()) {
            audio.sound(122);
            break true;
        }
        if b != 0 {
            audio.sound(keys.press(1 << b.trailing_zeros()));
        }
    };
    if accepted {
        for elapsed in 0..46 {
            show(&keys, 0., Some(elapsed), None)?;
        }
        *name = keys.name.iter().collect();
    }
    for tick in 1..=ticks {
        let shade = if accepted && matches!(next, Fade::Light(_)) {
            Fade::Light(ticks)
        } else {
            Fade::Black(ticks)
        };
        show(
            &keys,
            story::eased(tick, ticks),
            None,
            Some(shade.colour(tick, true)),
        )?;
    }
    Ok(Some(accepted))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn keyboard_matches_regional_grid_and_edits_at_character_boundaries() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        for kind in [Kind::Player, Kind::Force] {
            let mut keys = Keys::load(&game, kind, "ABC")?;
            for row in 0..7 {
                for col in 0..15 {
                    assert_eq!(keys.hit(keys.centre(col, row)), Some(Key::Letter(col, row)));
                }
            }
            keys.press(LEFT);
            keys.press(UP);
            assert_eq!((keys.col, keys.row), (14, 6));
            keys.press(RIGHT);
            keys.press(DOWN);
            keys.press(L);
            keys.press(CROSS);
            assert_eq!(keys.name, ['A', 'B', keys.selected(), 'C']);
            keys.press(SQUARE);
            assert_eq!(keys.name, ['A', 'B', 'C']);
            keys.press(TRIANGLE);
            assert_eq!(keys.page, usize::from(keys.pages.len() > 1));
            for i in 0..ACTIONS.len() {
                assert_eq!(
                    keys.hit(Vec2::new(205. + i as f32 * 110., 446.)),
                    Some(Key::Button(keys.action(i).0))
                );
            }
            for _ in 0..=keys.title().most_letters {
                keys.press(CROSS);
            }
            assert_eq!(keys.name.len(), keys.title().most_letters);
            let legacy = Keys::load(&game, kind, "abcdefghijkl")?;
            assert_eq!(legacy.name.len(), 12);
        }
        Ok(())
    }
}
