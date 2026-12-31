use std::path::Path;

use capsule_network::account::{PlayerName, PublicKey};
use capsule_network::service::{ContestNumber, TournamentName};
use redb::backends::InMemoryBackend;
use redb::{
    Database, Key, ReadTransaction, ReadableDatabase as _, ReadableTable as _, TableDefinition,
    WriteTransaction,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{StoreError, StoredAccount, StoredContest, StoredTournament};

/// The players by their keys.
const ACCOUNTS: TableDefinition<'_, &[u8], &[u8]> = TableDefinition::new("accounts");
/// The keys of the players by their names, as names are compared.
const NAMES: TableDefinition<'_, &str, &[u8]> = TableDefinition::new("names");
/// The contests that are over by their numbers.
const CONTESTS: TableDefinition<'_, u64, &[u8]> = TableDefinition::new("contests");
/// How many of something there has been, by its name.
const COUNTS: TableDefinition<'_, &str, u64> = TableDefinition::new("counts");
/// The name of the contests among the counts.
const CONTEST_COUNT: &str = "contests";
/// The tournaments by their names.
const TOURNAMENTS: TableDefinition<'_, &str, &[u8]> = TableDefinition::new("tournaments");

/// The file where the server keeps the players, each change of which is there once it is made.
#[derive(Debug)]
pub struct ServerStore(Database);

impl ServerStore {
    /// Opens the file, which is made the first time.
    ///
    /// # Errors
    /// Fails when the file cannot be used, or when another server uses it.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self(Database::create(path)?).prepared()
    }

    /// Remembers everything as long as the server runs, and nothing afterwards.
    ///
    /// # Errors
    /// Fails when there is no memory left.
    pub fn in_memory() -> Result<Self, StoreError> {
        Self(Database::builder().create_with_backend(InMemoryBackend::new())?).prepared()
    }

    /// Makes the tables that are missing, so that they can be read.
    fn prepared(self) -> Result<Self, StoreError> {
        self.write(|changes| {
            changes.open_table(ACCOUNTS)?;
            changes.open_table(NAMES)?;
            changes.open_table(CONTESTS)?;
            changes.open_table(COUNTS)?;
            changes.open_table(TOURNAMENTS)?;
            Ok(())
        })?;
        Ok(self)
    }

    fn read(&self) -> Result<ReadTransaction, StoreError> {
        Ok(self.0.begin_read().map_err(Box::new)?)
    }

    /// Changes several things at once, all of them or none.
    fn write(
        &self,
        change: impl FnOnce(&WriteTransaction) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let changes = self.0.begin_write().map_err(Box::new)?;
        change(&changes)?;
        Ok(changes.commit()?)
    }

    /// Everybody.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn accounts(&self) -> Result<Vec<StoredAccount>, StoreError> {
        let table = self.read()?.open_table(ACCOUNTS)?;
        let mut accounts = Vec::new();
        for entry in table.iter()? {
            accounts.push(serde_json::from_slice(entry?.1.value())?);
        }
        Ok(accounts)
    }

    /// A player.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn account(&self, key: &PublicKey) -> Result<Option<StoredAccount>, StoreError> {
        self.find(ACCOUNTS, key.as_bytes().as_slice())
    }

    /// Whoever has a name, whatever the case of its letters is.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn named(&self, name: &PlayerName) -> Result<Option<PublicKey>, StoreError> {
        let table = self.read()?.open_table(NAMES)?;
        let key = table.get(name.folded().as_str())?;
        Ok(key.and_then(|key| Some(PublicKey::new(key.value().try_into().ok()?))))
    }

    /// Writes some players, whose names are theirs from then on.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn keep(&self, accounts: &[&StoredAccount]) -> Result<(), StoreError> {
        self.write(|changes| {
            let mut table = changes.open_table(ACCOUNTS)?;
            let mut names = changes.open_table(NAMES)?;
            for account in accounts {
                let key = account.key.as_bytes().as_slice();
                table.insert(key, serde_json::to_vec(account)?.as_slice())?;
                names.insert(account.name.folded().as_str(), key)?;
            }
            Ok(())
        })
    }

    /// Forgets a player, whose name is free from then on.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn forget(&self, account: &StoredAccount) -> Result<(), StoreError> {
        self.write(|changes| {
            changes
                .open_table(ACCOUNTS)?
                .remove(account.key.as_bytes().as_slice())?;
            changes
                .open_table(NAMES)?
                .remove(account.name.folded().as_str())?;
            Ok(())
        })
    }

    /// The number of a contest that starts, which no other one ever has.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn next_contest(&self) -> Result<ContestNumber, StoreError> {
        let mut number = ContestNumber::default();
        self.write(|changes| {
            let mut table = changes.open_table(COUNTS)?;
            let last = table.get(CONTEST_COUNT)?.map_or(0, |last| last.value());
            number = ContestNumber(last).next();
            table.insert(CONTEST_COUNT, number.0)?;
            Ok(())
        })?;
        Ok(number)
    }

    /// Writes how a contest ends, with what it changes for its players.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn keep_contest(&self, number: ContestNumber, contest: &StoredContest) -> Result<(), StoreError> {
        self.insert(CONTESTS, number.0, contest)
    }

    /// A contest that is over.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn contest(&self, number: ContestNumber) -> Result<Option<StoredContest>, StoreError> {
        self.find(CONTESTS, number.0)
    }

    /// Where a tournament is.
    ///
    /// # Errors
    /// Fails when the file cannot be read.
    pub fn tournament(&self, name: &TournamentName) -> Result<Option<StoredTournament>, StoreError> {
        self.find(TOURNAMENTS, name.as_str())
    }

    /// Writes where a tournament is.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn keep_tournament(
        &self,
        name: &TournamentName,
        tournament: &StoredTournament,
    ) -> Result<(), StoreError> {
        self.insert(TOURNAMENTS, name.as_str(), tournament)
    }

    fn find<'k, K: Key + 'static, T: DeserializeOwned>(
        &self,
        table: TableDefinition<'_, K, &'static [u8]>,
        key: K::SelfType<'k>,
    ) -> Result<Option<T>, StoreError> {
        let table = self.read()?.open_table(table)?;
        let found = table.get(key)?;
        Ok(found
            .map(|found| serde_json::from_slice(found.value()))
            .transpose()?)
    }

    fn insert<'k, K: Key + 'static>(
        &self,
        table: TableDefinition<'_, K, &'static [u8]>,
        key: K::SelfType<'k>,
        content: &impl Serialize,
    ) -> Result<(), StoreError> {
        let content = serde_json::to_vec(content)?;
        self.write(|changes| {
            changes.open_table(table)?.insert(key, content.as_slice())?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use capsule_network::friend::FriendBook;
    use capsule_network::service::{ContestKind, ContestOutcome};

    use super::*;
    use crate::store::TournamentStage;
    use crate::tournament::Bracket;

    fn account(name: &str, key: u8) -> StoredAccount {
        StoredAccount::new(
            PublicKey::new([key; PublicKey::BYTES]),
            name.parse().expect("a name"),
            FriendBook::default(),
            1000,
            7,
        )
    }

    #[test]
    fn a_name_is_the_one_of_its_player_until_the_server_forgets_them() {
        let store = ServerStore::in_memory().expect("a store");
        let (kou, mana) = (account("Kou", 1), account("Mana", 2));
        store.keep(&[&kou, &mana]).expect("two players");
        let named = |name: &str| store.named(&name.parse().expect("a name")).expect("an answer");
        assert_eq!(named("KOU"), Some(kou.key));
        assert_eq!(named("Kakeru"), None);
        assert_eq!(store.account(&mana.key).expect("an answer"), Some(mana.clone()));
        store.forget(&kou).expect("a player");
        assert_eq!(named("Kou"), None);
        assert_eq!(store.accounts().expect("everybody"), [mana]);
    }

    #[test]
    fn everything_is_there_when_the_server_starts_again() {
        let path = std::env::temp_dir().join(format!("capsule_store_{}.redb", std::process::id()));
        let kou = account("Kou", 1);
        let contest = StoredContest {
            kind: ContestKind::Ranked,
            players: [kou.key, PublicKey::new([2; PublicKey::BYTES])],
            outcome: ContestOutcome::Won,
            change: 16,
            ended_at: 9,
        };
        let name: TournamentName = "express".parse().expect("a name");
        let tournament = StoredTournament {
            entrants: vec![kou.key],
            stage: TournamentStage::Playing(Bracket::new(&contest.players)),
        };
        {
            let store = ServerStore::open(&path).expect("a new store");
            assert_eq!(store.next_contest().expect("a number"), ContestNumber(1));
            store.keep(&[&kou]).expect("a player");
            store.keep_contest(ContestNumber(4), &contest).expect("a contest");
            store.keep_tournament(&name, &tournament).expect("a tournament");
        }
        {
            let store = ServerStore::open(&path).expect("the same store");
            assert_eq!(store.accounts().expect("everybody"), [kou]);
            assert_eq!(store.next_contest().expect("a number"), ContestNumber(2));
            assert_eq!(store.contest(ContestNumber(4)).expect("an answer"), Some(contest));
            assert_eq!(store.tournament(&name).expect("an answer"), Some(tournament));
        }
        std::fs::remove_file(path).expect("the file of the test");
    }
}
