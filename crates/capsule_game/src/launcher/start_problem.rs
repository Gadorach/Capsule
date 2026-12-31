use capsule_content::library::LibraryError;

use crate::interface::InterfaceTexts;
use crate::program::DiscRefusal;

/// Why the game cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartProblem {
    /// The disc is refused.
    Disc(DiscRefusal),
    /// Something else is wrong, as the log tells it.
    Other(String),
}

impl StartProblem {
    /// What prevented a disc from being used.
    pub fn of(error: &anyhow::Error) -> Self {
        let library = error.downcast_ref::<LibraryError>();
        library
            .and_then(DiscRefusal::of)
            .map_or_else(|| Self::Other(format!("{error:#}")), Self::Disc)
    }

    /// The problem in one line.
    pub fn message(&self, texts: &InterfaceTexts) -> String {
        match self {
            Self::Disc(refusal) if refusal.detail.is_empty() => texts.interface(refusal.text).to_owned(),
            Self::Disc(refusal) => format!("{} ({})", texts.interface(refusal.text), refusal.detail),
            Self::Other(error) => error.clone(),
        }
    }

    /// The reason in a few words, and what it is about.
    pub fn lines<'a>(&'a self, texts: &'a InterfaceTexts) -> [&'a str; 2] {
        match self {
            Self::Disc(refusal) => [texts.interface(refusal.text), &refusal.detail],
            Self::Other(error) => [texts.interface("cannot_start"), error],
        }
    }
}
