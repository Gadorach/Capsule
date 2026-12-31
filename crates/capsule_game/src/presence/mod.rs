//! Tells Discord what the player does, when the content says how.

mod card_courier;
mod card_party;
mod card_picture;
mod known_words;
#[cfg(windows)]
mod launch_command;
mod presence_card;
mod presence_error;
mod presence_link;
mod presence_teller;

use card_courier::CardCourier;
use card_party::CardParty;
use card_picture::CardPicture;
use known_words::known_words;
use presence_card::PresenceCard;
use presence_error::PresenceError;
use presence_link::PresenceLink;

pub use presence_teller::PresenceTeller;
#[cfg(test)]
pub(crate) use presence_teller::told_card;
