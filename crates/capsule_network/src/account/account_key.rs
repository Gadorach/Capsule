use std::fmt;
use std::str::FromStr;

use argon2::{Algorithm, Argon2, Params, Version};
use ed25519_dalek::{Signer as _, SigningKey};
use serde::{Deserialize, Serialize};

use super::{Password, PlayerName, PublicKey, Vow, digits};

/// Bytes of a key.
const KEY_BYTES: usize = 32;
/// Kibibytes that making a key takes, since anybody can compare the public one with those of many passwords.
const KEY_MEMORY: u32 = 64 * 1024;
/// Times this memory is gone through.
const KEY_PASSES: u32 = 3;
/// What comes before the name of the account, so that the same password elsewhere never gives the same key.
const KEY_PURPOSE: &str = "capsule account key: ";
/// What comes before the key of a friend, so that nothing else can be signed in its place.
const VOW_PURPOSE: &[u8] = b"capsule friendship: ";

/// What proves that a computer is the one of the player of an account.
///
/// It comes from the name and the password, so that no computer has to know the accounts.
/// It is written on the computer of the player, who then never writes the password again.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AccountKey(SigningKey);

/// There is no key.
#[derive(Debug, thiserror::Error)]
pub enum AccountKeyError {
    /// The password gives none.
    #[error("the password gives no key")]
    Derivation(#[source] argon2::Error),
    /// A text is not one.
    #[error("the key of an account is written with the digits of {KEY_BYTES} bytes")]
    Text,
}

impl AccountKey {
    /// The key of an account, which takes a moment so that passwords cannot be tried one after the other.
    ///
    /// # Errors
    /// Fails when the computer lacks memory for it.
    pub fn new(name: &PlayerName, password: &Password) -> Result<Self, AccountKeyError> {
        let salt = format!("{KEY_PURPOSE}{}", name.folded());
        let costs = Params::new(KEY_MEMORY, KEY_PASSES, Params::DEFAULT_P_COST, Some(KEY_BYTES));
        let costs = costs.map_err(AccountKeyError::Derivation)?;
        let mut key = [0; KEY_BYTES];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, costs)
            .hash_password_into(password.as_bytes(), salt.as_bytes(), &mut key)
            .map_err(AccountKeyError::Derivation)?;
        Ok(Self(SigningKey::from_bytes(&key)))
    }

    /// What the others know the player by.
    #[must_use]
    pub fn public(&self) -> PublicKey {
        PublicKey::new(self.0.verifying_key().to_bytes())
    }

    /// Its bytes, which prove to another computer who the player is.
    pub(crate) fn to_bytes(&self) -> [u8; KEY_BYTES] {
        self.0.to_bytes()
    }

    #[cfg(feature = "direct")]
    pub(crate) fn signing_key(&self) -> &SigningKey {
        &self.0
    }

    /// A fresh, unsaved identity for a disposable test server.
    /// # Errors
    /// Fails when the system cannot supply random bytes.
    #[cfg(feature = "direct")]
    pub fn temporary() -> Result<Self, crate::direct::Error> {
        let mut seed = [0; KEY_BYTES];
        crate::direct::random(&mut seed)?;
        Ok(Self(SigningKey::from_bytes(&seed)))
    }

    /// Agrees to be the friend of another player.
    #[must_use]
    pub fn vow(&self, friend: &PublicKey) -> Vow {
        Vow::new(self.0.sign(&vowed_words(friend)).to_bytes())
    }
}

/// What is signed to be the friend of a player.
pub(super) fn vowed_words(friend: &PublicKey) -> Vec<u8> {
    [VOW_PURPOSE, friend.as_bytes()].concat()
}

impl FromStr for AccountKey {
    type Err = AccountKeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let key = digits::read(text).ok_or(AccountKeyError::Text)?;
        Ok(Self(SigningKey::from_bytes(&key)))
    }
}

impl TryFrom<String> for AccountKey {
    type Error = AccountKeyError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<AccountKey> for String {
    fn from(key: AccountKey) -> Self {
        digits::written(&key.to_bytes())
    }
}

impl fmt::Debug for AccountKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("AccountKey").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> PlayerName {
        text.parse().expect("a name")
    }

    fn key(name: &PlayerName, password: &str) -> AccountKey {
        AccountKey::new(name, &password.parse().expect("a password")).expect("a key")
    }

    #[test]
    fn the_name_and_the_password_give_the_same_key_everywhere() {
        let own = key(&name("Kou"), "a password");
        // The case of the letters does not matter.
        assert_eq!(key(&name("KOU"), "a password"), own);
        assert_ne!(key(&name("Kou"), "another one").public(), own.public());
        assert_ne!(key(&name("Mana"), "a password").public(), own.public());
    }

    #[test]
    fn only_a_player_agrees_to_be_the_friend_of_another() {
        let (kou, mana) = (key(&name("Kou"), "a password"), key(&name("Mana"), "a password"));
        let vow = kou.vow(&mana.public());
        assert!(kou.public().has_vowed(&mana.public(), &vow));
        assert!(!kou.public().has_vowed(&kou.public(), &vow));
        assert!(!mana.public().has_vowed(&kou.public(), &vow));
        assert!(!mana.public().has_vowed(&mana.public(), &vow));
        let text = String::from(vow);
        assert_eq!(Vow::try_from(text).expect("a vow"), vow);
    }

    #[test]
    fn a_key_is_written_and_read_again() {
        let own = key(&name("Kou"), "a password");
        let text = String::from(own.clone());
        assert_eq!(text.parse::<AccountKey>().expect("a key"), own);
        assert!(!format!("{own:?}").contains(&text));
        for wrong in [
            "",
            "0",
            &text[1..],
            &text.replace(&text[..1], "x"),
            &"é".repeat(32),
        ] {
            assert!(wrong.parse::<AccountKey>().is_err(), "{wrong}");
        }
        let public = own.public();
        assert_eq!(public.to_string().parse(), Ok(public));
    }
}
