use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use capsule_content::definition::ServiceDefinition;
use capsule_content::library::ContentLibrary;
use capsule_network::account::PlayerName;
use capsule_network::friend::Occupation;
use capsule_network::game::GameLink;
use capsule_network::link::{LinkEnd, LinkEntry, LinkNews, PlayerLink};
use capsule_network::meeting::MeetingPlace;
use capsule_network::message::{Refusal, SignInRefusal};
use capsule_network::party::{MemberNote, PartyPass, PartyState, PublicParty};
use capsule_network::service::{PlayerRequest, ServerAddress};
use capsule_screen::network::NetworkOrder;
use rhai::Dynamic;
use rhai::serde::to_dynamic;
use tracing::{info, warn};

use super::{
    AccountSource, ContestRequest, DeskLine, DeskNotice, DeskPreparation, DeskTrouble, FoundParty, Lobby,
    OpenLine, PreparedEntry, PrizeChest, ReportedTrouble, ServedPlayer, WrittenAccount,
};
use crate::activity::GameSession;
use crate::background::Stopped;
use crate::online::known_server::{meeting_place, server_address};
use crate::online::room::{GatheredRoom, GatheringStep, RoomEnd, RoomStart};
use crate::online::shared::{KnownContent, RoomOffer, shared_parts};
use crate::screen::ScreenView;
use crate::settings::{AccountFile, OnlineSettings, StoredAccount, UserFolder};

mod contests;
mod prizes;
mod reports;

/// Time before the first try after nobody has answered.
const FIRST_REST: Duration = Duration::from_secs(5);
/// Doublings of that time, one for each try that fails.
const MOST_DOUBLINGS: u32 = 4;

/// Keeps the player online with the account of the computer, as long as the content has a service for it.
#[derive(Debug)]
pub struct OnlineDesk {
    /// Where the player meets the others instead of where the service says.
    choice: OnlineSettings,
    /// Where the player meets the others, if they do.
    meeting: Option<MeetingPlace>,
    /// The server that keeps the accounts, if there is one.
    server: Option<ServerAddress>,
    file: Option<AccountFile>,
    /// Folder of the friends of each account.
    friends: Option<PathBuf>,
    account: Option<StoredAccount>,
    /// What the player plays with, once something is played.
    library: Option<Arc<ContentLibrary>>,
    service: Option<Arc<ServiceDefinition>>,
    /// What that content is for the others, once it has been looked at.
    known: Option<KnownContent>,
    /// What the player does, as the others know it.
    occupation: Option<Occupation>,
    /// What the player shows the others of their party.
    note: MemberNote,
    line: DeskLine,
    /// What the server has told.
    served: ServedPlayer,
    /// The mods that the server gives.
    chest: PrizeChest,
    /// What lets the player into a party, until they are online.
    pass: Option<PartyPass>,
    /// Whether the computer goes online by itself.
    is_wanted: bool,
    /// Whether the player waits to be online.
    is_asked: bool,
    /// Tries that have failed since the player was online.
    failed_tries: u32,
    trouble: Option<ReportedTrouble>,
    notices: Vec<DeskNotice>,
    /// What the scripts are told, as long as nothing changes.
    told: Option<Dynamic>,
}

impl OnlineDesk {
    /// Uses the account that the computer remembers, if any.
    pub fn new(choice: OnlineSettings, folder: Option<&UserFolder>) -> Self {
        let file = folder.map(UserFolder::account);
        let account = file.as_ref().and_then(|file| {
            let account = file.read();
            // The source of the failure would show the key.
            account.unwrap_or_else(|error| {
                warn!("the account cannot be used: {error}");
                None
            })
        });
        Self {
            choice,
            meeting: None,
            server: None,
            file,
            friends: folder.map(UserFolder::friends),
            is_wanted: account.is_some(),
            account,
            library: None,
            service: None,
            known: None,
            occupation: None,
            note: MemberNote::default(),
            line: DeskLine::Closed,
            served: ServedPlayer::default(),
            chest: PrizeChest::new(folder.map(UserFolder::gifts)),
            pass: None,
            is_asked: false,
            failed_tries: 0,
            trouble: None,
            notices: Vec::new(),
            told: None,
        }
    }

    /// Obeys the screen of the player and tells it what happens, and gives the game of the party once it starts.
    pub fn follow(&mut self, session: &GameSession, now: Instant) -> Option<RoomStart> {
        self.look_at(session.library());
        for order in session.take_network_orders() {
            self.obey(order);
        }
        self.tell_occupation(session, true);
        self.connect(now);
        self.hear(session, now);
        self.follow_contest();
        let start = self.gather();
        session.tell_network(self.told());
        start
    }

    /// Keeps the player online while they play with others, whose game knows nothing of it.
    pub fn watch(&mut self, session: &GameSession, now: Instant) {
        self.tell_occupation(session, false);
        self.connect(now);
        self.hear(session, now);
    }

    /// Goes back to the screen of the player after the game of the party, and tells why it is over if it is not as it should be.
    pub fn come_back(&mut self, end: Option<RoomEnd>) {
        self.told = None;
        if let DeskLine::Open(line) = &mut self.line {
            line.is_playing = false;
        }
        let is_contest = self
            .served
            .summons
            .as_ref()
            .is_some_and(|summons| summons.port.is_some());
        self.end_contest(end.as_ref());
        // The server tells what becomes of a battle that counts, whoever has left it.
        if let Some(end) = end.filter(|end| !(is_contest && matches!(end, RoomEnd::Deserted))) {
            self.refuse(&DeskTrouble::Room(end));
        }
    }

    /// Whether the player waits for something of the others.
    pub const fn is_busy(&self) -> bool {
        self.is_asked
            || match &self.line {
                DeskLine::Open(line) => line.room.is_some() || line.start.is_some(),
                DeskLine::Closed | DeskLine::Resting { .. } | DeskLine::Preparing(_) => false,
            }
    }

    /// Takes what the player has to be told since the last call, the screen of the service telling it by itself.
    pub fn take_notices(&mut self) -> Vec<DeskNotice> {
        let mut notices = std::mem::take(&mut self.notices);
        if self.is_ready() {
            notices.clear();
        }
        notices
    }

    /// Whether the player is where the others find them.
    fn is_ready(&self) -> bool {
        self.occupation
            .as_ref()
            .is_some_and(|occupation| occupation.is_ready)
    }

    /// The friends who want the player in their party.
    pub fn invitations(&self) -> Vec<PlayerName> {
        let friends = self.lobby().map_or(&[] as &[_], |lobby| &lobby.friends);
        let inviting = friends.iter().filter(|friend| friend.has_invited);
        inviting.map(|friend| friend.name.clone()).collect()
    }

    /// Goes into the party of a friend.
    pub fn join(&mut self, name: PlayerName) {
        self.trouble = None;
        self.told = None;
        if let Some(link) = self.link() {
            link.join(name);
        }
    }

    /// Goes into the party that a pass is for, as soon as the player is online.
    pub fn use_pass(&mut self, pass: PartyPass) {
        (self.trouble, self.told) = (None, None);
        self.pass = Some(pass);
        self.show_pass();
    }

    fn show_pass(&mut self) {
        if let Some((link, pass)) = self.link().zip(self.pass) {
            link.use_pass(pass);
            self.pass = None;
        }
    }

    /// Who is with the player, if they are online.
    pub fn party(&self) -> Option<&PartyState> {
        self.lobby().map(|lobby| &lobby.party)
    }

    /// Follows the content of the player, on which what the others know depends.
    fn look_at(&mut self, library: &Arc<ContentLibrary>) {
        if let Some(known) = &mut self.library {
            if Arc::ptr_eq(known, library) {
                return;
            }
            let has_other_prizes = known.paths.carried != library.paths.carried;
            // The game of the others does not depend on what the player has won.
            if has_other_prizes && known.paths.is_same_but_carried(&library.paths) {
                *known = Arc::clone(library);
                return;
            }
        }
        self.close();
        self.known = None;
        self.occupation = None;
        self.service = library.services.values().next().cloned().map(Arc::new);
        self.meeting = self
            .service
            .as_ref()
            .and_then(|service| meeting_place(&self.choice, service));
        let server = self
            .service
            .as_ref()
            .and_then(|service| self.choice.server(service));
        self.server = server.and_then(server_address);
        self.library = Some(Arc::clone(library));
    }

    fn close(&mut self) {
        self.line = DeskLine::Closed;
        self.served = ServedPlayer::default();
        self.chest.leave();
        self.is_asked = false;
        self.told = None;
    }

    fn lobby(&self) -> Option<&Lobby> {
        match &self.line {
            DeskLine::Open(line) => line.lobby.as_ref(),
            DeskLine::Closed | DeskLine::Resting { .. } | DeskLine::Preparing(_) => None,
        }
    }

    /// What passes the orders of a player who is online.
    fn link(&self) -> Option<&PlayerLink> {
        match &self.line {
            DeskLine::Open(line) => line.lobby.as_ref().map(|_| &line.link),
            DeskLine::Closed | DeskLine::Resting { .. } | DeskLine::Preparing(_) => None,
        }
    }

    fn obey(&mut self, order: NetworkOrder) {
        // A screen does both by itself, for a player who may still read why something else is not done.
        if !matches!(order, NetworkOrder::TellParty(_) | NetworkOrder::AskParties) {
            self.trouble = None;
        }
        self.told = None;
        let outcome = match order {
            NetworkOrder::SignIn {
                name,
                password,
                is_new,
            } => self.sign_in(&name, password.reveal(), is_new),
            NetworkOrder::Connect => {
                if matches!(self.line, DeskLine::Resting { .. }) {
                    self.line = DeskLine::Closed;
                }
                self.is_wanted = true;
                Ok(())
            }
            NetworkOrder::SignOut => {
                self.close();
                self.forget_account();
                Ok(())
            }
            NetworkOrder::Befriend(name) => self.about(&name, PlayerLink::befriend),
            NetworkOrder::Unfriend(name) => self.about(&name, PlayerLink::unfriend),
            NetworkOrder::Invite(name) => self.about(&name, PlayerLink::invite),
            NetworkOrder::Decline(name) => self.about(&name, PlayerLink::decline),
            NetworkOrder::Join(name) => self.about(&name, PlayerLink::join),
            NetworkOrder::TellParty(note) => self.show_note(note),
            NetworkOrder::ShowParty(is_public) => {
                self.link()
                    .into_iter()
                    .for_each(|link| link.show_party(is_public));
                Ok(())
            }
            NetworkOrder::AskParties => {
                self.link().into_iter().for_each(PlayerLink::ask_parties);
                Ok(())
            }
            NetworkOrder::EnterParty(id) => self.enter_party(&id),
            NetworkOrder::Expel(name) => self.about(&name, PlayerLink::expel),
            NetworkOrder::LeaveParty => {
                self.link().into_iter().for_each(PlayerLink::leave_party);
                Ok(())
            }
            NetworkOrder::Start => {
                self.link().into_iter().for_each(PlayerLink::start);
                Ok(())
            }
            NetworkOrder::JoinGame(wants) => {
                self.link().into_iter().for_each(|link| link.enter(wants));
                Ok(())
            }
            NetworkOrder::Seek => self.ask_contest(ContestRequest::Seek),
            NetworkOrder::StopSeeking => {
                self.stop_seeking();
                Ok(())
            }
            NetworkOrder::Enter(name) => self.enter_tournament(&name),
            NetworkOrder::Withdraw(name) => self.withdraw(&name),
            NetworkOrder::Rank => self.ask_server(PlayerRequest::Rank),
            NetworkOrder::ForgetVerdict => {
                self.served.verdict = None;
                Ok(())
            }
            // Only the game of a battle that counts knows who has won it.
            NetworkOrder::TellWinner(_) | NetworkOrder::Forget => Ok(()),
        };
        if let Err(trouble) = outcome {
            self.refuse(&trouble);
        }
    }

    /// Asks something about another player.
    fn about(&self, name: &str, ask: fn(&PlayerLink, PlayerName)) -> Result<(), DeskTrouble> {
        let name = name.parse().map_err(|_| DeskTrouble::Name)?;
        if let Some(link) = self.link() {
            ask(link, name);
        }
        Ok(())
    }

    /// Shows something to the others of the party.
    fn show_note(&mut self, note: String) -> Result<(), DeskTrouble> {
        let note = MemberNote::try_from(note).context("what the player shows");
        let note = note.map_err(DeskTrouble::Failed)?;
        if let Some(link) = self.link() {
            link.show_note(note.clone());
        }
        self.note = note;
        Ok(())
    }

    /// Goes into one of the parties that the server has told.
    fn enter_party(&self, id: &str) -> Result<(), DeskTrouble> {
        let parties = self.lobby().and_then(|lobby| lobby.parties.as_ref());
        let party = parties.into_iter().flatten().find(|party| party.told.id == id);
        let party = party.ok_or(DeskTrouble::Refused(Refusal::GoneParty))?;
        if let Some(link) = self.link() {
            link.use_pass(party.pass);
        }
        Ok(())
    }

    /// Learns which parties everybody may come into.
    fn find_parties(&mut self, parties: Option<Vec<PublicParty>>) {
        if let DeskLine::Open(line) = &mut self.line {
            let found = parties.map(|parties| parties.into_iter().map(FoundParty::new).collect());
            line.lobby.get_or_insert_default().parties = found;
        }
    }

    fn sign_in(&mut self, name: &str, password: &str, is_new: bool) -> Result<(), DeskTrouble> {
        let account = WrittenAccount {
            name: name.parse().map_err(|_| DeskTrouble::Name)?,
            password: password.parse().map_err(|_| DeskTrouble::Password)?,
            is_new,
        };
        if self.meeting.is_none() {
            return Err(DeskTrouble::NoRelay);
        }
        self.close();
        self.prepare(AccountSource::Written(account));
        self.is_asked = matches!(self.line, DeskLine::Preparing(_));
        Ok(())
    }

    fn forget_account(&mut self) {
        self.account = None;
        self.is_wanted = false;
        if let Some(Err(error)) = self.file.as_ref().map(AccountFile::forget) {
            warn!("the account is not forgotten: {:#}", anyhow::Error::from(error));
        }
    }

    /// Tells the others what the player does when it has changed.
    fn tell_occupation(&mut self, session: &GameSession, is_own: bool) {
        let Some(service) = &self.service else {
            return;
        };
        let screen = session.played_screen().map(ScreenView::id);
        let activity = service.activity(screen).as_str();
        let is_ready = is_own && screen == Some(&service.screen);
        let is_known = |known: &Occupation| known.activity.as_str() == activity && known.is_ready == is_ready;
        if self.occupation.as_ref().is_some_and(is_known) {
            return;
        }
        let activity = match activity.parse() {
            Ok(activity) => activity,
            Err(error) => {
                warn!("the others are not told of `{activity}`: {error}");
                return;
            }
        };
        let occupation = Occupation { activity, is_ready };
        if let DeskLine::Open(line) = &mut self.line {
            line.link.occupy(occupation.clone());
            if !is_ready {
                (line.room, line.start) = (None, None);
            }
        }
        self.occupation = Some(occupation);
        self.told = None;
    }

    /// Goes online with the account of the computer when it is time to.
    fn connect(&mut self, now: Instant) {
        let is_time = match &self.line {
            DeskLine::Closed => self.is_wanted,
            DeskLine::Resting { until } => now >= *until,
            DeskLine::Preparing(_) | DeskLine::Open(_) => false,
        };
        if !is_time || self.meeting.is_none() {
            return;
        }
        if let Some(account) = self.account.clone() {
            self.prepare(AccountSource::Stored(account));
        }
    }

    fn prepare(&mut self, account: AccountSource) {
        let Some(library) = self.library.clone() else {
            return;
        };
        let preparation = DeskPreparation {
            account,
            known: self.known.clone(),
            library,
        };
        self.told = None;
        match preparation.start() {
            Ok(prepared) => self.line = DeskLine::Preparing(prepared),
            Err(error) => self.give_up(&DeskTrouble::Failed(error.into())),
        }
    }

    /// Stays away until the player asks for something else.
    fn give_up(&mut self, trouble: &DeskTrouble) {
        self.close();
        self.is_wanted = false;
        self.refuse(trouble);
    }

    /// Hears what the others tell.
    fn hear(&mut self, session: &GameSession, now: Instant) {
        if let DeskLine::Preparing(prepared) = &self.line
            && let Some(prepared) = prepared.poll()
        {
            let prepared = prepared.map_err(|stopped: Stopped| DeskTrouble::Failed(stopped.into()));
            let opened = prepared.flatten().and_then(|entry| self.open(entry));
            if let Err(trouble) = opened {
                self.give_up(&trouble);
            }
        }
        while let DeskLine::Open(line) = &mut self.line
            && let Some(news) = line.link.poll()
        {
            self.told = None;
            match news {
                LinkNews::SignedIn(name) => {
                    line.account.name = name;
                    line.lobby = Some(Lobby::default());
                    let account = line.account.clone();
                    self.welcome(account);
                }
                LinkNews::Friends(friends) => {
                    let lobby = line.lobby.get_or_insert_default();
                    self.notices.extend(lobby.meet(friends));
                }
                LinkNews::Party(party) => {
                    let lobby = line.lobby.get_or_insert_default();
                    self.notices.extend(lobby.gather(party));
                    self.show_pass();
                }
                LinkNews::Parties(parties) => self.find_parties(parties),
                LinkNews::Refused(refusal) => self.hear_refusal(refusal),
                LinkNews::Gathering(game) => self.bring(game, session),
                LinkNews::Server(is_there) => {
                    self.served.see(is_there);
                    if !is_there {
                        self.chest.leave();
                    }
                }
                LinkNews::Told(message) => self.hear_server(*message, now),
                LinkNews::Prize { request, files } => self.chest.receive(&request, files),
                LinkNews::Ended(end) => self.end(end, now),
            }
        }
    }

    /// Goes online.
    fn open(&mut self, entry: PreparedEntry) -> Result<(), DeskTrouble> {
        let PreparedEntry { account, known } = entry;
        self.told = None;
        let fingerprint = known.fingerprint.clone();
        self.known = Some(known);
        let meeting = self.meeting.clone().ok_or(DeskTrouble::NoRelay)?;
        let occupation = self.occupation.clone().context("what the player does");
        let stored = StoredAccount {
            name: account.name.clone(),
            key: account.key.clone(),
        };
        let link = PlayerLink::open(LinkEntry {
            meeting,
            server: self.server.clone(),
            account,
            friends: self.friends.clone(),
            fingerprint,
            occupation: occupation.map_err(DeskTrouble::Failed)?,
            note: self.note.clone(),
        });
        self.line = DeskLine::Open(Box::new(OpenLine {
            link: link.map_err(|error| DeskTrouble::Failed(error.into()))?,
            account: stored,
            lobby: None,
            room: None,
            start: None,
            is_playing: false,
        }));
        Ok(())
    }

    /// Remembers the account.
    fn welcome(&mut self, account: StoredAccount) {
        info!("the player is online");
        (self.is_wanted, self.is_asked) = (true, false);
        self.failed_tries = 0;
        self.trouble = None;
        if self.account.as_ref() == Some(&account) {
            return;
        }
        if let Some(Err(error)) = self.file.as_ref().map(|file| file.write(&account)) {
            warn!("the account is not remembered: {:#}", anyhow::Error::from(error));
        }
        self.account = Some(account);
    }

    /// Tells what is not the same when the game of a party is another one.
    fn hear_refusal(&mut self, refusal: Refusal) {
        let difference = match &refusal {
            Refusal::OtherGame(theirs) => {
                let own = self.known.as_ref();
                own.and_then(|own| own.fingerprint.difference(theirs))
            }
            _ => None,
        };
        self.refuse(&difference.map_or(DeskTrouble::Refused(refusal), DeskTrouble::OtherGame));
    }

    /// Gives the others what they need to play with this computer, or leaves them when the player does something else.
    fn bring(&mut self, game: GameLink, session: &GameSession) {
        let is_ready = self.is_ready();
        let (DeskLine::Open(line), Some(service), Some(known)) = (&mut self.line, &self.service, &self.known)
        else {
            return;
        };
        if !is_ready {
            return;
        }
        let library = session.library();
        let offer = RoomOffer {
            seed: fastrand::u64(..),
            edition: library.assets.disc().image.game_id().to_owned(),
            voices: known.voices.clone(),
            saved: shared_parts(session.own_saves(), &service.shares),
            gifts: self.chest.offered_gifts(),
            prizes: self.chest.offered_prizes(line.account.key.public()),
            note: self.note.clone(),
        };
        match offer.pack() {
            Ok(offer) => line.room = Some(GatheredRoom::new(game, offer, known.choices.clone())),
            Err(error) => self.refuse(&DeskTrouble::Failed(error.into())),
        }
    }

    /// Hears what the others bring, and gives the game once everybody is there.
    fn gather(&mut self) -> Option<RoomStart> {
        let contest = self.contest();
        let (DeskLine::Open(line), Some(service)) = (&mut self.line, &self.service) else {
            return None;
        };
        if let (Some(room), Some(lobby)) = (line.room.take(), &line.lobby) {
            match room.follow(service, contest, &lobby.party) {
                GatheringStep::Waits(room) => line.room = Some(room),
                // The game starts once what the server gives for it is there.
                GatheringStep::Starts(start) => line.start = Some(start),
                GatheringStep::IsOver => self.refuse(&DeskTrouble::Cancelled),
                GatheringStep::Failed(error) => self.refuse(&DeskTrouble::Failed(error)),
            }
        }
        self.start()
    }

    /// Tries again later, unless the account is not one the computer can use.
    fn end(&mut self, end: LinkEnd, now: Instant) {
        let DeskLine::Open(line) = std::mem::take(&mut self.line) else {
            return;
        };
        self.is_asked = false;
        self.chest.leave();
        let is_stored = self
            .account
            .as_ref()
            .is_some_and(|account| account.key == line.account.key);
        let is_passing = matches!(&end, LinkEnd::Unreachable(_) | LinkEnd::Lost(_));
        let is_wrong = matches!(
            &end,
            LinkEnd::TurnedAway(SignInRefusal::UnknownAccount | SignInRefusal::WrongPassword)
        );
        if is_stored && is_passing {
            self.rest(now);
        } else {
            self.is_wanted = false;
        }
        if is_stored && is_wrong {
            self.forget_account();
        }
        self.refuse(&DeskTrouble::Link(end));
    }

    fn rest(&mut self, now: Instant) {
        let wait = FIRST_REST * 2_u32.pow(self.failed_tries.min(MOST_DOUBLINGS));
        self.failed_tries += 1;
        self.line = DeskLine::Resting { until: now + wait };
    }

    fn refuse(&mut self, trouble: &DeskTrouble) {
        match trouble {
            DeskTrouble::Failed(error) | DeskTrouble::Room(RoomEnd::Failed(error)) => {
                warn!("the player is not served: {error:?}");
            }
            DeskTrouble::Room(RoomEnd::StatesDiffer(difference)) => warn!("the game is over: {difference}"),
            trouble => info!(?trouble, "the player is not served"),
        }
        self.told = None;
        self.trouble = Some(trouble.report());
    }

    /// What the scripts are told.
    fn told(&mut self) -> Dynamic {
        if self.service.is_none() {
            return Dynamic::UNIT;
        }
        if self.told.is_none() {
            let told = to_dynamic(self.report()).unwrap_or_else(|error| {
                warn!("the friends cannot be told: {error}");
                Dynamic::UNIT
            });
            self.told = Some(told.into_shared());
        }
        self.told.clone().unwrap_or(Dynamic::UNIT)
    }
}
