use std::collections::VecDeque;

/// Most steps that can be undone.
const DEPTH: usize = 512;

/// What something was before each of its changes.
#[derive(Debug, Clone)]
pub struct EditHistory<T> {
    past: VecDeque<T>,
    undone: Vec<T>,
}

impl<T> Default for EditHistory<T> {
    fn default() -> Self {
        Self {
            past: VecDeque::new(),
            undone: Vec::new(),
        }
    }
}

impl<T> EditHistory<T> {
    /// Remembers what it was before a change.
    pub fn record(&mut self, before: T) {
        self.undone.clear();
        self.past.push_back(before);
        if self.past.len() > DEPTH {
            self.past.pop_front();
        }
    }

    /// Goes back before the last change, and tells whether there was one.
    pub fn undo(&mut self, now: &mut T) -> bool {
        let before = self.past.pop_back();
        before.is_some_and(|before| {
            self.undone.push(std::mem::replace(now, before));
            true
        })
    }

    /// Does the last change that was undone again, and tells whether there was one.
    pub fn redo(&mut self, now: &mut T) -> bool {
        let after = self.undone.pop();
        after.is_some_and(|after| {
            self.past.push_back(std::mem::replace(now, after));
            true
        })
    }

    /// Whether there is something to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Whether there is something to do again.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_undone_and_done_again() {
        let mut history = EditHistory::default();
        let mut value = 1;
        for next in [2, 3] {
            history.record(value);
            value = next;
        }
        assert!(history.undo(&mut value) && value == 2);
        assert!(history.undo(&mut value) && value == 1);
        assert!(!history.undo(&mut value));
        assert!(history.redo(&mut value) && value == 2);
        history.record(value);
        value = 9;
        assert!(!history.can_redo());
        assert!(history.undo(&mut value) && value == 2);
    }

    #[test]
    fn the_oldest_changes_are_forgotten() {
        let mut history = EditHistory::default();
        for step in 0..DEPTH + 10 {
            history.record(step);
        }
        let mut value = DEPTH + 10;
        while history.undo(&mut value) {}
        assert_eq!(value, 10);
    }
}
