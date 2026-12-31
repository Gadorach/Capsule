use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use super::UpdateNews;
use super::update_order::UpdateOrder;
use super::update_thread::UpdateThread;
use crate::download::UpdateSource;
use crate::placing::GameFolder;

/// Name of the thread.
const THREAD: &str = "update";

/// What looks for the next release and has it come, which stops as soon as this is dropped.
///
/// It has its own thread, so that the game never waits for the server.
/// Nothing is ever told when there is no next release, or when the server does not answer.
#[derive(Debug)]
pub struct UpdateLink {
    news: Arc<Mutex<Option<UpdateNews>>>,
    orders: UnboundedSender<UpdateOrder>,
    /// Dropped to tell the thread that the player goes.
    _presence: oneshot::Sender<()>,
}

impl UpdateLink {
    /// Looks for the next release of a copy of the game.
    ///
    /// # Errors
    /// Fails when the system refuses the thread.
    pub fn open(game: GameFolder, source: UpdateSource) -> io::Result<Self> {
        let news = Arc::new(Mutex::new(None));
        let (orders, obeyed) = unbounded_channel();
        let (presence, gone) = oneshot::channel();
        let thread = UpdateThread {
            game,
            source,
            orders: obeyed,
            news: Arc::clone(&news),
        };
        let named = thread::Builder::new().name(THREAD.to_owned());
        named.spawn(move || thread.follow(gone))?;
        Ok(Self {
            news,
            orders,
            _presence: presence,
        })
    }

    /// What there is to tell of the next release.
    #[must_use]
    pub fn news(&self) -> Option<UpdateNews> {
        self.news.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Has the files of the next release come.
    pub fn download(&self) {
        self.ask(UpdateOrder::Download);
    }

    /// Puts them where they belong, the game having to start again afterwards.
    pub fn place(&self) {
        self.ask(UpdateOrder::Place);
    }

    fn ask(&self, order: UpdateOrder) {
        // The thread has nothing to do any more when it does not listen.
        let _ = self.orders.send(order);
    }
}
