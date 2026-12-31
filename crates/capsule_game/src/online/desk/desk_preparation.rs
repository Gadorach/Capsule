use std::io;
use std::sync::Arc;

use anyhow::Context as _;
use capsule_content::library::ContentLibrary;
use capsule_network::account::{AccountKey, Password, PlayerName};
use capsule_network::link::AccountChoice;

use super::DeskTrouble;
use crate::background::Pending;
use crate::online::shared::KnownContent;
use crate::settings::StoredAccount;

/// Name of the thread that makes the key of an account.
const THREAD: &str = "account";

/// What a computer needs before it goes online.
#[derive(Debug)]
pub(super) struct DeskPreparation {
    pub(super) account: AccountSource,
    /// What the content is for the others, when it is already known.
    pub(super) known: Option<KnownContent>,
    /// What the player plays with.
    pub(super) library: Arc<ContentLibrary>,
}

/// Where an account comes from.
#[derive(Debug)]
pub(super) enum AccountSource {
    /// The computer remembers it.
    Stored(StoredAccount),
    /// The player has just written it.
    Written(WrittenAccount),
}

/// An account as the player writes it.
#[derive(Debug)]
pub(super) struct WrittenAccount {
    pub(super) name: PlayerName,
    pub(super) password: Password,
    /// Whether the player makes it.
    pub(super) is_new: bool,
}

/// What a computer goes online with.
#[derive(Debug)]
pub(super) struct PreparedEntry {
    pub(super) account: AccountChoice,
    pub(super) known: KnownContent,
}

impl DeskPreparation {
    /// Makes the key of the account and looks at the content, in another thread.
    pub(super) fn start(self) -> io::Result<Pending<Result<PreparedEntry, DeskTrouble>>> {
        Pending::start(THREAD, move || self.prepare().map_err(DeskTrouble::Failed))
    }

    fn prepare(self) -> anyhow::Result<PreparedEntry> {
        let account = match self.account {
            AccountSource::Stored(StoredAccount { name, key }) => AccountChoice {
                name,
                key,
                is_new: false,
                is_known: true,
            },
            AccountSource::Written(WrittenAccount {
                name,
                password,
                is_new,
            }) => AccountChoice {
                key: AccountKey::new(&name, &password).context("the key of the account")?,
                name,
                is_new,
                is_known: false,
            },
        };
        let known = match self.known {
            Some(known) => known,
            None => KnownContent::of(&self.library).context("what the game is made of")?,
        };
        Ok(PreparedEntry { account, known })
    }
}
