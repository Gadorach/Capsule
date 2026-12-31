/// The states one can go back to.
#[derive(Debug, Clone)]
pub struct History<T> {
    states: Vec<T>,
    /// Position of the current one.
    current: usize,
}

impl<T> History<T> {
    /// Starts from a state.
    #[must_use]
    pub fn new(state: T) -> Self {
        Self {
            states: vec![state],
            current: 0,
        }
    }

    /// The state as it is now.
    #[must_use]
    pub fn current(&self) -> &T {
        &self.states[self.current]
    }

    /// Goes to a new state, which forgets those that had been undone.
    pub fn record(&mut self, state: T) {
        self.states.truncate(self.current + 1);
        self.states.push(state);
        self.current += 1;
    }

    /// Puts another state in the place of the current one, which forgets those that had been undone.
    pub fn replace(&mut self, state: T) {
        self.states.truncate(self.current);
        self.states.push(state);
    }

    /// Goes to a state if it is another one than the current one.
    pub fn follow(&mut self, state: &T)
    where
        T: Clone + PartialEq,
    {
        if self.current() != state {
            self.record(state.clone());
        }
    }

    /// Whether there is a state before the current one.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        self.current > 0
    }

    /// Whether there is a state after the current one.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        self.current + 1 < self.states.len()
    }

    /// Goes back to the state before, and tells whether there is one.
    pub const fn undo(&mut self) -> bool {
        let can_undo = self.can_undo();
        if can_undo {
            self.current -= 1;
        }
        can_undo
    }

    /// Goes on to the state after, and tells whether there is one.
    pub const fn redo(&mut self) -> bool {
        let can_redo = self.can_redo();
        if can_redo {
            self.current += 1;
        }
        can_redo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_undone_comes_back_until_something_else_changes() {
        let mut history = History::new('a');
        assert!(!history.undo() && !history.redo());
        history.record('b');
        history.record('c');
        assert!(history.undo());
        assert_eq!(*history.current(), 'b');
        assert!(history.redo());
        assert_eq!(*history.current(), 'c');
        assert!(history.undo() && history.undo() && !history.undo());
        history.record('d');
        assert!(!history.can_redo());
        history.replace('e');
        assert_eq!(*history.current(), 'e');
        assert!(history.undo());
        assert_eq!(*history.current(), 'a');
        history.replace('f');
        assert!(!history.can_undo() && !history.can_redo());
    }

    #[test]
    fn a_state_that_stays_the_same_is_not_a_change() {
        let mut history = History::new('a');
        history.follow(&'a');
        assert!(!history.can_undo());
        history.follow(&'b');
        assert!(history.undo());
        history.follow(&'a');
        assert!(history.can_redo());
        history.follow(&'c');
        assert_eq!((*history.current(), history.can_redo()), ('c', false));
    }
}
