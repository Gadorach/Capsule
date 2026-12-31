use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// Things to do for a thread, the last one that has been asked for coming first.
#[derive(Debug)]
pub struct WorkQueue<T> {
    state: Mutex<QueueState<T>>,
    /// Tells that the state has changed.
    change: Condvar,
}

#[derive(Debug)]
struct QueueState<T> {
    waiting: Vec<T>,
    /// Whether one that is no longer in the queue is being done.
    is_busy: bool,
    /// Whether nobody asks for anything any more.
    is_closed: bool,
}

impl<T> Default for WorkQueue<T> {
    fn default() -> Self {
        Self {
            state: Mutex::new(QueueState {
                waiting: Vec::new(),
                is_busy: false,
                is_closed: false,
            }),
            change: Condvar::new(),
        }
    }
}

impl<T> WorkQueue<T> {
    /// Asks for something.
    pub fn add(&self, work: T) {
        self.state().waiting.push(work);
        self.change.notify_all();
    }

    /// Waits for something to do, the one before being done, or gives nothing once the queue is closed.
    pub fn next(&self) -> Option<T> {
        let mut state = self.state();
        state.is_busy = false;
        self.change.notify_all();
        loop {
            if state.is_closed {
                return None;
            }
            if let Some(work) = state.waiting.pop() {
                state.is_busy = true;
                return Some(work);
            }
            state = self.change.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits until everything that has been asked for is done.
    pub fn finish(&self) {
        let is_working =
            |state: &mut QueueState<T>| !state.is_closed && (state.is_busy || !state.waiting.is_empty());
        let _finished = self
            .change
            .wait_while(self.state(), is_working)
            .unwrap_or_else(PoisonError::into_inner);
    }

    /// Does nothing any more.
    pub fn close(&self) {
        self.state().is_closed = true;
        self.change.notify_all();
    }

    /// Whether nothing is done any more.
    pub fn is_closed(&self) -> bool {
        self.state().is_closed
    }

    fn state(&self) -> MutexGuard<'_, QueueState<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};
    use std::thread;

    use super::*;

    #[test]
    fn the_last_thing_asked_for_comes_first() {
        let queue = WorkQueue::default();
        for work in 0..3 {
            queue.add(work);
        }
        assert_eq!([queue.next(), queue.next()], [Some(2), Some(1)]);
        queue.close();
        assert_eq!(queue.next(), None);
        assert!(queue.is_closed());
        queue.finish();
    }

    #[test]
    fn the_end_of_the_work_is_waited_for() {
        let queue = Arc::new(WorkQueue::default());
        queue.finish();
        queue.add(());
        let (sender, done) = mpsc::channel();
        let worker = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || {
                while queue.next().is_some() {
                    sender.send(()).expect("someone who waits");
                }
            })
        };
        queue.finish();
        assert_eq!(done.try_recv(), Ok(()));
        queue.close();
        worker.join().expect("a thread that ends");
    }
}
