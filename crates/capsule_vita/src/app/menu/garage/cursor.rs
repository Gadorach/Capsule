//! Stick motion is continuous. A cell or wheel slot is only a target:
//! passing over one never moves the hand, the box or the wheel.
use super::*;
use glam::Vec2;
use touch::{Finger, Hit};

#[derive(Clone, Copy)]
pub(super) struct Cursor {
    point: Vec2,
    scroll: Vec2,
    over: Option<Hit>,
    pub(super) source: Option<Hit>,
    pub(super) wheel: usize,
    turned: Option<u64>,
}

impl Cursor {
    pub(super) fn item(self, stock: &Stock) -> Option<usize> {
        match self.source.or(self.over)? {
            Hit::Box(i) => stock.box_ids.get(i),
            Hit::Ring(i) => stock.slots().get(i),
            _ => None,
        }
        .copied()
    }

    fn advance(&mut self, motion: Vec2, count: usize, turn: u8, frame: u64) {
        // garage.toml: 6.2222222 desk units per tick. A box cell is 40
        // units wide, about 70 pixels across in the middle of this view.
        let next = self.point + motion * Vec2::new(1., -1.) * (6.2222222 * 70. / 40.);
        self.point = next.clamp(Vec2::new(58., 100.), Vec2::new(924., 478.));
        let groups = count.div_ceil(40);
        let end = Vec2::new(200. * groups.saturating_sub(1) as f32, 120.);
        let push = (next - self.point) * (40. / 70.);
        self.scroll = (self.scroll + push).clamp(Vec2::ZERO, end);
        // The wheel scrolls independently of the hovered slot.
        if (60..=196).contains(&turn) {
            self.turned = None;
        } else if self.turned.is_none_or(|t| frame.saturating_sub(t) >= 8) {
            self.wheel = wrap(self.wheel.saturating_sub(2), if turn < 60 { -1 } else { 1 }, 30) + 2;
            self.turned = Some(frame);
        }
    }
}

impl Desk {
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    pub(super) fn exercise_cursor(&self, game: &Game, ui: &mut Ui, c: &mut Campaign) -> Result<()> {
        let mut h = Hand::default();
        let mut paint = |h: &Hand, c: &Campaign, name: &str| -> Result<()> {
            ui.begin();
            self.draw(game, c, h, ui);
            if !name.is_empty() {
                screenshot(ui, &format!("stick-{name}.ppm"))?;
            }
            ui.finish();
            Ok(())
        };
        paint(&h, c, "")?;
        let mut tick = 0;
        let mut aim = |h: &mut Hand, c: &Campaign, hit: Hit| -> Result<()> {
            let point = self
                .targets
                .borrow()
                .iter()
                .find(|(_, target)| *target == hit)
                .map(|&(p, _)| p)
                .context("Missing stick target")?;
            for _ in 0..120 {
                let here = h.point().unwrap_or_else(|| self.targets.borrow()[0].0);
                let delta = point - here;
                if delta.length() < 1. {
                    break;
                }
                let stick = (delta / 10.888889).clamp_length_max(1.) * Vec2::new(1., -1.);
                self.move_cursor(h, &c.stock, stick, 128, tick);
                tick += 1;
            }
            ensure!(h.highlight(hit), "Stick missed {hit:?}");
            Ok(())
        };
        for (from, to, expected, name) in [
            (Hit::Box(1), Hit::Ring(1), &[0, 1][..], "insert"),
            (Hit::Ring(1), Hit::Ring(0), &[1, 0][..], "reorder"),
            (Hit::Ring(0), Hit::Box(1), &[0][..], "remove"),
        ] {
            aim(&mut h, c, from)?;
            let old = c.stock.slots().to_vec();
            ensure!(h.cursor_input(&mut c.stock, CROSS) == Some(true), "Stick pickup");
            aim(&mut h, c, to)?;
            ensure!(
                self.preview_slots(&h, &c.stock).as_ref() == expected,
                "Stick preview"
            );
            paint(&h, c, name)?;
            ensure!(
                h.cursor_input(&mut c.stock, CIRCLE) == Some(true) && c.stock.slots() == old,
                "Stick cancel"
            );
            aim(&mut h, c, from)?;
            ensure!(h.cursor_input(&mut c.stock, CROSS) == Some(true), "Second pickup");
            aim(&mut h, c, to)?;
            ensure!(
                h.cursor_input(&mut c.stock, CROSS) == Some(true) && c.stock.slots() == expected,
                "Stick drop"
            );
            paint(&h, c, "")?;
        }
        ensure!(c.stock.units[1].experience == 37, "Moved the wrong copy");
        checkpoint!("Force Edit: continuous stick pickup, reorder, removal and cancellation passed");
        Ok(())
    }
    pub(super) fn move_cursor(&self, h: &mut Hand, stock: &Stock, motion: Vec2, turn: u8, frame: u64) {
        let mut cursor = h.cursor.unwrap_or_else(|| {
            let current = if h.focus == Focus::Ring {
                Hit::Ring(h.slot)
            } else {
                Hit::Box(h.cell)
            };
            let point = self
                .targets
                .borrow()
                .iter()
                .find(|(_, hit)| *hit == current)
                .map_or(Vec2::new(135., 156.), |&(xy, _)| xy);
            let source = h
                .held
                .take()
                .map(Hit::Ring)
                .or_else(|| h.incoming.take().map(|_| Hit::Box(h.cell)));
            Cursor {
                point,
                scroll: h.scroll(),
                source,
                over: None,
                wheel: h.slot,
                turned: None,
            }
        });
        cursor.advance(motion, stock.box_ids.len(), turn, frame);
        cursor.over = self.hit(cursor.point);
        match cursor.over {
            Some(Hit::Box(n)) => {
                h.cell = n;
                h.focus = Focus::Box;
            }
            Some(Hit::Ring(n)) => {
                h.slot = n;
                h.focus = Focus::Ring;
            }
            _ => h.focus = Focus::Box,
        }
        h.cursor = Some(cursor);
    }
}

impl Hand {
    pub(super) fn scroll(&self) -> Vec2 {
        self.cursor.map_or_else(
            || {
                Vec2::new(
                    200. * (self.cell / 40) as f32,
                    (self.cell % 40 / 5).saturating_sub(4) as f32 * 40.,
                )
            },
            |c| c.scroll,
        )
    }
    pub(super) fn highlight(&self, hit: Hit) -> bool {
        if let Some(f) = self.finger {
            return f.over == Some(hit);
        }
        if let Some(c) = self.cursor {
            return c.over == Some(hit);
        }
        match self.focus {
            Focus::Box => hit == Hit::Box(self.cell),
            Focus::Ring => hit == Hit::Ring(self.slot),
        }
    }
    pub(super) fn point(&self) -> Option<Vec2> {
        self.cursor
            .map(|c| c.point)
            .or_else(|| self.finger.map(|f| f.point))
    }
    pub(super) fn drag(&self) -> Option<Finger> {
        self.cursor
            .and_then(|c| Some(Finger::stick(c.source?, c.point, c.over)))
            .or(self.finger)
    }

    /// A pickup is a preview. The original roster survives cancellation.
    /// The d-pad can still take over from the stick during a move.
    pub(super) fn cursor_input(&mut self, stock: &mut Stock, b: u32) -> Option<bool> {
        let mut c = self.cursor?;
        if b == 0 {
            return None;
        }
        if b & CIRCLE != 0 && c.source.is_some() {
            c.source = None;
            self.cursor = Some(c);
            self.clamp(stock);
            return Some(true);
        }
        if b & CROSS != 0 {
            let Some(over) = c.over else { return Some(false) };
            if let Some(from) = c.source {
                if from != over {
                    c.source = None;
                    self.cursor = Some(c);
                    if !self.release(stock, from, over) {
                        c.source = Some(from);
                        self.cursor = Some(c);
                        return Some(false);
                    }
                }
                c.source = None;
            } else if c
                .item(stock)
                .is_some_and(|id| matches!(over, Hit::Ring(_)) || !stock.slots().contains(&id))
            {
                c.source = Some(over);
            } else {
                return Some(false);
            }
            self.cursor = Some(c);
            return Some(true);
        }
        if b & (LEFT | RIGHT | UP | DOWN | TRIANGLE | L | R) != 0 {
            if c.source.is_some() && b & (TRIANGLE | L | R) != 0 {
                return Some(false);
            }
            self.cursor = None;
            self.clamp(stock);
            match c.source {
                Some(Hit::Ring(n)) => {
                    self.held = Some(n);
                    self.focus = Focus::Ring;
                }
                Some(Hit::Box(n)) => {
                    if !self.take(stock, stock.box_ids[n]) {
                        self.cursor = Some(c);
                        return Some(false);
                    }
                }
                _ => (),
            }
        } else if c.source.is_some() {
            return Some(false);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stick_stops_between_cells_and_pushes_the_box_only_at_the_edge() {
        let mut c = Cursor {
            point: Vec2::new(202., 156.),
            scroll: Vec2::ZERO,
            over: Some(Hit::Box(1)),
            source: None,
            wheel: 0,
            turned: None,
        };
        for frame in 0..3 {
            c.advance(Vec2::X, 200, 128, frame);
        }
        let p = c.point;
        assert!(p.x > 230. && p.x < 240.);
        c.advance(Vec2::ZERO, 200, 128, 4);
        assert_eq!(c.point, p);
        assert_eq!(c.scroll, Vec2::ZERO);
        for frame in 5..250 {
            c.advance(Vec2::X, 200, 128, frame);
        }
        assert_eq!(c.scroll.x, 800.);
        c.advance(Vec2::ZERO, 200, 200, 251);
        assert_eq!(c.wheel, 3);
        assert_eq!(c.point.x, 924.);
    }
}
