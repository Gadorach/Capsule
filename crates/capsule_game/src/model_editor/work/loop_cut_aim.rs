use capsule_modelling::mesh::element::EdgeKey;
use capsule_modelling::operation::cutting::LoopCut;

/// Most cuts of a ring at once.
const MOST_CUTS: u32 = 64;

/// The cut of a ring of faces while the player still looks for the ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoopCutAim {
    /// The edge under the mouse.
    pub(super) edge: Option<EdgeKey>,
    /// How many times the ring is cut.
    pub(super) cuts: u32,
}

impl LoopCutAim {
    /// A single cut, before any edge is found.
    pub(super) const NONE: Self = Self { edge: None, cuts: 1 };

    /// Adds some cuts, or takes some away when there are less than none.
    pub(super) fn add(&mut self, cuts: i32) {
        self.cuts = self.cuts.saturating_add_signed(cuts).clamp(1, MOST_CUTS);
    }

    /// The cut in the middle of the edges, once there is an edge.
    pub(super) fn cut(self) -> Option<LoopCut> {
        Some(LoopCut {
            edge: self.edge?,
            cuts: self.cuts,
            slide: 0.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_cut_at_least_once() {
        let mut aim = LoopCutAim::NONE;
        aim.add(-3);
        assert_eq!(aim.cuts, 1);
        aim.add(4);
        assert_eq!(aim.cuts, 5);
        aim.add(i32::MAX);
        assert_eq!(aim.cuts, MOST_CUTS);
        assert_eq!(aim.cut(), None);
    }
}
