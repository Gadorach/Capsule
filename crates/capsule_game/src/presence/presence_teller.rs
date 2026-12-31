use std::process;
use std::time::SystemTime;

use capsule_content::definition::{PresenceDefinition, PresencePicture, PresenceSubject};
use capsule_network::party::{PartyPass, PartyState};
use tracing::warn;

use super::{CardCourier, CardParty, CardPicture, PresenceCard, known_words};
use crate::activity::GameSession;
use crate::screen::ScreenView;

/// Tells others what the player does, as long as the content says how.
#[derive(Debug)]
pub struct PresenceTeller {
    /// What sets those who play here apart from the other players of the game.
    party_name: String,
    /// When the player has started, in seconds since 1970.
    start: i64,
    listener: Option<Listener>,
}

/// An application of Discord that is told what the player does.
#[derive(Debug)]
struct Listener {
    application: String,
    /// What it has been told last.
    card: Option<PresenceCard>,
    /// What brings it the cards, unless the system has refused it.
    courier: Option<CardCourier>,
}

impl PresenceTeller {
    /// The player starts at that time.
    pub fn new(start: SystemTime) -> Self {
        let start = start.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        Self {
            party_name: format!("{}-{}", process::id(), start.as_nanos()),
            start: i64::try_from(start.as_secs()).unwrap_or(i64::MAX),
            listener: None,
        }
    }

    /// Tells what the game shows when it has changed, and who is in the party of a player who is online.
    pub fn follow(&mut self, session: &GameSession, party: Option<&PartyState>) {
        let Some(presence) = session.library().presences.values().next() else {
            self.listener = None;
            return;
        };
        let listener = self.listener.take();
        let listener = listener.filter(|listener| listener.application == presence.application);
        let listener = listener.unwrap_or_else(|| Listener::new(presence.application.clone()));
        let card = PresenceCard {
            party: self.party(presence, session, party),
            start: self.start,
            ..told_card(presence, session)
        };
        self.listener.insert(listener).hear(card);
    }

    /// Those who play together, near or far.
    fn party(
        &self,
        presence: &PresenceDefinition,
        session: &GameSession,
        party: Option<&PartyState>,
    ) -> Option<CardParty> {
        let waits = presence
            .moment(session.screen().map(ScreenView::id))
            .waits_for_others;
        let online = party.and_then(|party| CardParty::online(party, waits));
        online.or_else(|| {
            let battle = session.battle()?;
            CardParty::here(&self.party_name, battle.cast().players, battle.most_players())
        })
    }

    /// The pass of somebody to whom the player goes from Discord, if they have done so since the last call.
    pub fn take_pass(&self) -> Option<PartyPass> {
        let pass = self.listener.as_ref()?.courier.as_ref()?.pass()?;
        let pass = pass.parse();
        pass.inspect_err(|error| warn!("what Discord gives is not a pass: {error}"))
            .ok()
    }
}

impl Listener {
    fn new(application: String) -> Self {
        let courier = CardCourier::start(&application);
        Self {
            courier: courier
                .inspect_err(|error| warn!("Discord is told nothing: {error}"))
                .ok(),
            card: None,
            application,
        }
    }

    fn hear(&mut self, card: PresenceCard) {
        if self.card.as_ref() == Some(&card) {
            return;
        }
        if let Some(courier) = &self.courier {
            courier.take(card.clone());
        }
        self.card = Some(card);
    }
}

/// What is told of what the game shows, without any time.
pub(crate) fn told_card(presence: &PresenceDefinition, session: &GameSession) -> PresenceCard {
    let library = session.library();
    let subject = PresenceSubject {
        screen: session.screen().map(ScreenView::id),
        mission: session.battle().and_then(|battle| battle.cast().mission.as_ref()),
    };
    let known = known_words(library, session.screen(), session.battle());
    let words = known
        .iter()
        .map(|(word, told)| (word.as_str(), told.as_str()))
        .collect();
    let told = |picture: &PresencePicture| {
        let name = presence.picture_name(picture, &words)?;
        Some(CardPicture::told(name, &picture.text, &library.languages))
    };
    let moment = presence.moment(subject.screen);
    let picture = moment.pictures.iter().find_map(told);
    let mut badges = moment.badge.iter().chain(&presence.badge).filter_map(told);
    PresenceCard {
        lines: presence.told(subject, &library.languages, &words),
        // The same picture is not shown twice.
        badge: badges.find(|badge| picture.as_ref().is_some_and(|picture| picture.name != badge.name)),
        picture,
        ..PresenceCard::default()
    }
}
