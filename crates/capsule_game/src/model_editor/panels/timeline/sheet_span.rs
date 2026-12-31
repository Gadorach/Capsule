/// Least number of frames that are seen at once.
const LEAST_FRAMES: f32 = 4.0;
/// Largest number of frames that are seen at once, next to how many the movement has.
const MOST_TIMES: f32 = 4.0;

/// The frames that are seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SheetSpan {
    /// The first one.
    pub(super) first: f32,
    /// How many there are.
    pub(super) count: f32,
}

impl SheetSpan {
    /// The whole of a movement.
    pub(super) const fn whole(length: f32) -> Self {
        Self {
            first: 0.0,
            count: length.max(LEAST_FRAMES),
        }
    }

    /// Shows more frames, or less of them, one of them staying where it is.
    pub(super) fn zoomed(self, times: f32, around: f32, length: f32) -> Self {
        let most = length.max(LEAST_FRAMES) * MOST_TIMES;
        let count = (self.count / times).clamp(LEAST_FRAMES, most);
        let first = around - (around - self.first) * count / self.count;
        Self { first, count }.within(length)
    }

    /// Shows frames that come later.
    pub(super) fn moved(self, frames: f32, length: f32) -> Self {
        let first = self.first + frames;
        Self { first, ..self }.within(length)
    }

    /// Keeps some of the movement in sight.
    fn within(self, length: f32) -> Self {
        Self {
            first: self.first.min(length).max(-self.count / 2.0),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_stays_where_it_is_while_the_others_come_closer() {
        let whole = SheetSpan::whole(100.0);
        let closer = whole.zoomed(2.0, 50.0, 100.0);
        assert_eq!((closer.first, closer.count), (25.0, 50.0));
        assert_eq!(whole.zoomed(1000.0, 50.0, 100.0).count, LEAST_FRAMES);
        assert_eq!(closer.moved(500.0, 100.0).first, 100.0);
        assert_eq!(SheetSpan::whole(0.0).count, LEAST_FRAMES);
    }
}
