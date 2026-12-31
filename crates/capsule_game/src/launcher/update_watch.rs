use std::path::PathBuf;

use capsule_update::link::{UpdateLink, UpdateNews, UpdateStep};
use tracing::warn;

use super::UpdatePlace;

/// What follows the next version of the game while the player has not started it.
#[derive(Debug)]
pub enum UpdateWatch {
    /// Nothing is known of any.
    Off,
    /// The server is asked.
    Asking(UpdateLink),
    /// The player is always told the same thing.
    Told(UpdateNews),
}

impl UpdateWatch {
    /// Begins to ask for the next version, which nothing waits for.
    pub fn new(place: Option<UpdatePlace>) -> Self {
        match place {
            None => Self::Off,
            Some(UpdatePlace::Told(news)) => Self::Told(news),
            Some(UpdatePlace::Server { game, source }) => match UpdateLink::open(game, source) {
                Ok(link) => Self::Asking(link),
                Err(error) => {
                    warn!("the next version is not asked for: {error}");
                    Self::Off
                }
            },
        }
    }

    /// What there is to tell of the next version.
    pub fn news(&self) -> Option<UpdateNews> {
        match self {
            Self::Off => None,
            Self::Asking(link) => link.news(),
            Self::Told(news) => Some(news.clone()),
        }
    }

    /// Has the files of the next version come.
    pub fn download(&self) {
        if let Self::Asking(link) = self {
            link.download();
        }
    }

    /// Puts them where they belong.
    pub fn place(&self) {
        if let Self::Asking(link) = self {
            link.place();
        }
    }

    /// Whether the files of the game are changing, or are no longer those of the program that is running.
    pub fn is_placing(&self) -> bool {
        self.news()
            .is_some_and(|news| matches!(news.step, UpdateStep::Placing | UpdateStep::Placed(_)))
    }

    /// The program of the next version, once its files are where they belong.
    pub fn placed(&self) -> Option<PathBuf> {
        match self.news()?.step {
            UpdateStep::Placed(program) => Some(program),
            _ => None,
        }
    }
}
