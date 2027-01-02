//! Hit the actual projected box cells and rotating wheel positions. Do not
//! change the inventory until release, so a cancelled drag is harmless.
use super::*;
use glam::Vec2;
pub(super) const MENU: u32 = 1 << 24;
pub(super) const SPEC: u32 = 1 << 25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Box(usize),
    Ring(usize),
    Board,
    Button(u32),
}

#[derive(Clone, Copy)]
pub(super) struct Finger {
    from: Hit,
    start: Option<Vec2>,
    pub(super) point: Vec2,
    pub(super) over: Option<Hit>,
}
pub(super) enum Action {
    Button(u32),
    Moved,
    Refused,
    None,
}

impl Finger {
    pub(super) fn dragging(self, hit: Hit) -> bool {
        self.from == hit
            && self
                .start
                .is_none_or(|start| self.point.distance_squared(start) > 14. * 14.)
    }
    pub(super) fn stick(from: Hit, point: Vec2, over: Option<Hit>) -> Self {
        Self {
            from,
            point,
            start: None,
            over,
        }
    }
    pub(super) fn carried(self, stock: &Stock) -> Option<usize> {
        if !self.dragging(self.from) {
            return None;
        }
        match self.from {
            Hit::Box(n) => stock.box_ids.get(n).filter(|id| !stock.slots().contains(id)),
            Hit::Ring(n) => stock.slots().get(n),
            _ => None,
        }
        .copied()
    }
}

pub(super) fn on_board(camera: Mat4, point: Vec2) -> Vec3 {
    let v = Vec3::new(point.x / 480. - 1., 1. - point.y / 272., 0.);
    let inverse = camera.inverse();
    let a = inverse.project_point3(v);
    let ray = inverse.project_point3(v.with_z(0.9)) - a;
    a - ray * (a.y / ray.y)
}

impl Desk {
    pub(super) fn preview_slots<'a>(&self, h: &Hand, stock: &'a Stock) -> std::borrow::Cow<'a, [usize]> {
        use std::borrow::Cow;
        let Some(f) = h.drag().filter(|_| h.held.is_none() && h.incoming.is_none()) else {
            return h.projection(stock);
        };
        let Some(id) = f.carried(stock) else {
            return Cow::Borrowed(stock.slots());
        };
        let mut slots = stock.slots().to_vec();
        match (f.from, f.over) {
            (Hit::Box(_), Some(Hit::Ring(n))) if n < slots.len() => slots[n] = id,
            (Hit::Box(_), Some(Hit::Ring(_))) if slots.len() < 30 => slots.push(id),
            (Hit::Ring(i), Some(Hit::Ring(n))) => {
                slots.remove(i);
                slots.insert(n.min(slots.len()), id);
            }
            (Hit::Ring(i), Some(Hit::Box(_) | Hit::Board)) => {
                slots.remove(i);
            }
            _ => (),
        }
        Cow::Owned(slots)
    }

    pub(super) fn hit(&self, point: Vec2) -> Option<Hit> {
        if point.y < 84. {
            return match point.x as i32 {
                46..=135 => Some(Hit::Button(L)),
                136..=278 => Some(Hit::Button(SELECT)),
                279..=378 => Some(Hit::Button(R)),
                624..=960 => Some(Hit::Button(START)),
                _ => None,
            };
        }
        if point.y >= 492. {
            return Some(Hit::Button(match point.x as i32 {
                ..=138 => SELECT,
                139..=230 => L,
                231..=305 => R,
                306..=386 => CIRCLE,
                387..=480 => TRIANGLE,
                481..=576 => MENU,
                577..=671 => CROSS,
                672..=771 => SPEC,
                _ => SQUARE,
            }));
        }
        self.targets
            .borrow()
            .iter()
            .rev()
            .filter_map(|&(centre, hit)| {
                let distance = centre.distance_squared(point);
                (distance < 39. * 39.).then_some((distance, hit))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, hit)| hit)
            .or_else(|| (point.x < 730.).then_some(Hit::Board))
    }
    pub(super) fn touch(&self, h: &mut Hand, s: &mut Stock) -> Action {
        let mut xy = [0.; 2];
        let point = (unsafe { desk::menu_pointer(xy.as_mut_ptr()) } != 0).then(|| Vec2::from(xy));
        self.point(h, s, point)
    }
    pub(super) fn point(&self, h: &mut Hand, s: &mut Stock, point: Option<Vec2>) -> Action {
        if let Some(point) = point {
            if h.cursor.is_some_and(|c| c.source.is_some()) {
                return Action::None;
            }
            h.cursor = None;
            let over = self.hit(point);
            if let Some(f) = &mut h.finger {
                f.point = point;
                f.over = over;
            } else if let Some(from) = over {
                h.finger = Some(Finger {
                    from,
                    start: Some(point),
                    point,
                    over,
                });
            }
            return Action::None;
        }
        let Some(f) = h.finger.take() else {
            return Action::None;
        };
        // Release into the last highlighted position, even if the wheel
        // has advanced another frame since the last touch sample.
        let Some(to) = f.over else {
            return Action::None;
        };
        if let Hit::Button(b) = to {
            return if f.from == to {
                Action::Button(b)
            } else {
                Action::None
            };
        }
        if matches!(f.from, Hit::Button(_)) {
            return Action::None;
        }
        if f.from == Hit::Board && f.dragging(Hit::Board) && h.free() {
            let delta = f.point - f.start.unwrap_or(f.point);
            let step = if delta.x.abs() > delta.y.abs() {
                if delta.x < 0. { 40 } else { -40 }
            } else if delta.y < 0. {
                5
            } else {
                -5
            };
            h.focus = Focus::Box;
            h.cell = h
                .cell
                .saturating_add_signed(step)
                .min(s.box_ids.len().saturating_sub(1));
            return Action::Moved;
        }
        if h.release(s, f.from, to) {
            Action::Moved
        } else {
            Action::Refused
        }
    }
}

impl Hand {
    pub(super) fn release(&mut self, s: &mut Stock, from: Hit, to: Hit) -> bool {
        if !self.free() {
            return match to {
                Hit::Ring(n) => {
                    self.slot = n.min(s.slots().len().saturating_sub(usize::from(self.held.is_some())));
                    self.input(s, CROSS)
                }
                Hit::Box(_) | Hit::Board => {
                    if let Some(i) = self.held.take() {
                        s.remove(i);
                    }
                    self.incoming = None;
                    self.focus = Focus::Box;
                    self.clamp(s);
                    true
                }
                _ => false,
            };
        }
        match (from, to) {
            (Hit::Box(a), Hit::Box(b)) if a != b && a < s.box_ids.len() && b < s.box_ids.len() => {
                s.box_ids.swap(a, b);
                self.cell = b;
                self.focus = Focus::Box;
            }
            (Hit::Box(i), Hit::Box(_)) if i < s.box_ids.len() => {
                self.cell = i;
                self.focus = Focus::Box;
                return self.input(s, CROSS);
            }
            (Hit::Box(i), Hit::Ring(n)) => {
                let Some(&id) = s.box_ids.get(i) else { return false };
                if s.slots().contains(&id) {
                    return false;
                }
                if n < s.slots().len() {
                    // A drop on an occupied position exchanges the two
                    // copies. The displaced copy remains in the box.
                    s.forces[s.active].slots[n] = id;
                    s.inspected(crate::campaign::Pick::Borg(id));
                } else if !s.insert(id, n) {
                    return false;
                }
                self.cell = i;
                self.focus = Focus::Ring;
                self.slot = n.min(s.slots().len() - 1);
            }
            (Hit::Ring(i), Hit::Ring(n)) if i < s.slots().len() => {
                self.focus = Focus::Ring;
                self.slot = n.min(s.slots().len() - 1);
                if i == n {
                    self.held = Some(i);
                } else {
                    return s.reorder(i, self.slot);
                }
            }
            (Hit::Ring(i), Hit::Box(_) | Hit::Board) if i < s.slots().len() => {
                let id = s.slots()[i];
                s.remove(i);
                self.focus = Focus::Box;
                self.cell = s.box_ids.iter().position(|&v| v == id).unwrap_or_default();
                self.clamp(s);
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn moving_copies_between_box_and_wheel_preserves_other_forces() -> Result<()> {
        use Hit::*;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut s = Campaign::new(&game, 3)?.stock;
        s.forces[1].slots = vec![0, 1];
        let mut hand = Hand::default();
        assert!(hand.release(&mut s, Box(1), Ring(4)));
        assert_eq!(s.slots(), [0, 1]);
        assert!(!hand.release(&mut s, Box(1), Ring(0)));
        assert!(hand.release(&mut s, Box(2), Ring(0)));
        assert_eq!(s.slots(), [2, 1]);
        assert!(hand.release(&mut s, Ring(1), Ring(0)));
        assert_eq!(s.slots(), [1, 2]);
        assert!(hand.release(&mut s, Ring(0), Board));
        assert!(hand.release(&mut s, Box(0), Box(1)));
        assert!(hand.release(&mut s, Box(1), Box(1)));
        assert!(hand.input(&mut s, CIRCLE));
        assert_eq!(s.slots(), [2]);
        assert_eq!(s.forces[1].slots, [0, 1]);
        assert_eq!(s.box_ids, [1, 0, 2]);
        assert!(hand.release(&mut s, Box(0), Ring(1)));
        assert!(hand.input(&mut s, DOWN));
        assert_eq!(hand.slot, 0);
        assert!(hand.input(&mut s, CROSS));
        assert!(hand.input(&mut s, UP));
        assert_eq!(hand.projection(&s).as_ref(), [1, 2]);
        assert!(hand.input(&mut s, SQUARE));
        assert_eq!(s.slots(), [1]);
        assert_eq!(s.forces[1].slots, [0, 1]);
        Ok(())
    }
}
