use capsule_network::friend::{FriendState, FriendTie};
use capsule_network::party::MemberState;

use super::OnlineDesk;
use crate::online::desk::{
    DeskLine, DeskReport, ReportedFriend, ReportedMember, ReportedServer, ReportedTongue,
};
use crate::online::shared::note_value;

impl OnlineDesk {
    /// Where the player is.
    fn step(&self) -> &'static str {
        if self.meeting.is_none() {
            return "no_relay";
        }
        match &self.line {
            DeskLine::Open(line) if line.lobby.is_some() => "online",
            DeskLine::Open(_) | DeskLine::Preparing(_) => "connecting",
            DeskLine::Resting { .. } => "resting",
            DeskLine::Closed if self.account.is_some() => "offline",
            DeskLine::Closed => "signed_out",
        }
    }

    /// What the scripts are told.
    pub(super) fn report(&self) -> DeskReport {
        let mut report = DeskReport {
            name: self.account.as_ref().map(|account| account.name.to_string()),
            trouble: self.trouble.clone(),
            ..DeskReport::new(self.step())
        };
        let DeskLine::Open(line) = &self.line else {
            return report;
        };
        let Some(lobby) = &line.lobby else {
            return report;
        };
        let library = self.library.as_ref().filter(|_| self.server.is_some());
        report.server = library.map(|library| {
            let languages = &library.languages;
            ReportedServer::new(&self.served, ReportedTongue { languages })
        });
        let mut friends: Vec<_> = lobby.friends.iter().collect();
        friends.sort_by_cached_key(|friend| (rank(friend), friend.name.folded()));
        report.friends = friends.into_iter().map(|friend| self.told_of(friend)).collect();
        let members = lobby.party.members.iter().map(|member| ReportedMember {
            name: member.name.to_string(),
            state: match member.state {
                MemberState::Away => "away",
                MemberState::Ready => "ready",
                MemberState::Playing => "playing",
            },
            note: note_value(&member.note),
            trip: member.trip,
        });
        report.party = members.collect();
        report.own = lobby.party.own;
        report.is_ready = lobby.party.is_ready();
        report.is_open = lobby.party.is_open;
        report.is_public = lobby.party.is_public();
        let parties = lobby.parties.as_ref();
        report.parties = parties.map(|parties| parties.iter().map(|party| party.told.clone()).collect());
        report.is_starting = line.is_playing || line.room.is_some() || line.start.is_some();
        report
    }

    fn told_of(&self, friend: &FriendState) -> ReportedFriend {
        let presence = friend.presence.as_ref();
        let activity = presence.zip(self.service.as_ref()).zip(self.library.as_ref());
        let activity = activity.and_then(|((presence, service), library)| {
            let known = service.activities.iter();
            let mut known = known.filter(|(id, _)| id.as_str() == presence.activity.as_str());
            let (_, activity) = known.next()?;
            let languages = library.languages.iter().map(String::as_str);
            activity.name.in_languages(languages)
        });
        ReportedFriend {
            name: friend.name.to_string(),
            tie: friend.tie,
            has_invited: friend.has_invited,
            is_online: presence.is_some(),
            activity: activity.unwrap_or_default().to_owned(),
            party: presence.map_or(0, |presence| presence.party),
            is_together: presence.is_some_and(|presence| presence.is_together),
        }
    }
}

/// Place of a friend among the others, those who wait for an answer coming first.
fn rank(friend: &FriendState) -> [bool; 4] {
    [
        friend.tie != FriendTie::Asks,
        !friend.has_invited,
        friend.presence.is_none(),
        friend.tie == FriendTie::Asked,
    ]
}
