//! Hit the actual projected box cells and rotating wheel positions. Do not
//! change the inventory until release, so a cancelled drag is harmless.
use super::*;
use glam::Vec2;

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
    start: Vec2,
    point: Vec2,
}
pub(super) enum Action {
    Button(u32),
    Moved,
    Refused,
    None,
}

impl Finger {
    pub(super) fn dragging(self, hit: Hit) -> bool {
        self.from == hit && self.point.distance_squared(self.start) > 14. * 14.
    }
    pub(super) fn draw(self, stock: &Stock, camera: Mat4, icon: impl Fn(usize, Vec3, f32), ui: &mut Ui) {
        if !self.dragging(self.from) {
            return;
        }
        let item = match self.from {
            Hit::Box(n) => stock.box_ids.get(n),
            Hit::Ring(n) => stock.slots().get(n),
            _ => None,
        };
        if let Some(&id) = item {
            let v = Vec3::new(self.point.x / 480. - 1., 1. - self.point.y / 272., 0.);
            let inverse = camera.inverse();
            let a = inverse.project_point3(v);
            let ray = inverse.project_point3(v.with_z(0.9)) - a;
            let p = a - ray * (a.y / ray.y);
            if p.is_finite() {
                icon(id, p, 0.55);
            }
            ui.rect([self.point.x - 26., self.point.y, 52., 4.], GOLD);
        }
    }
}

impl Desk {
    fn hit(&self, point: Vec2) -> Option<Hit> {
        if point.y < 76. {
            return match point.x as i32 {
                230..=365 => Some(Hit::Button(L)),
                595..=730 => Some(Hit::Button(R)),
                366..=594 => Some(Hit::Button(START)),
                _ => None,
            };
        }
        if point.y >= 438. {
            return match (point.x as i32, point.y as i32) {
                (150..=294, 501..) => Some(Hit::Button(SELECT)),
                (685..=850, 501..) => Some(Hit::Button(CIRCLE)),
                _ => None,
            };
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
            if let Some(f) = &mut h.finger {
                f.point = point;
            } else if let Some(from) = self.hit(point) {
                h.finger = Some(Finger {
                    from,
                    start: point,
                    point,
                });
            }
            return Action::None;
        }
        let Some(f) = h.finger.take() else {
            return Action::None;
        };
        let Some(to) = self.hit(f.point) else {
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
            let delta = f.point - f.start;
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
    fn release(&mut self, s: &mut Stock, from: Hit, to: Hit) -> bool {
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
        Ok(())
    }
}
