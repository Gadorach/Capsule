use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_content::modification::{CarriedModification, CarriedReach};
use capsule_network::account::PublicKey;
use capsule_network::service::{Prize, PrizeDigest, PrizeFiles, PrizeRequest};
use tracing::{info, warn};

use crate::background::Pending;
use crate::online::shared::RoomContent;
use crate::settings::GiftFolder;

/// Name of the thread that keeps a mod on the disk.
const THREAD: &str = "gift";

/// The mods that the server gives, which are never among those of the player.
#[derive(Debug, Default)]
pub(super) struct PrizeChest {
    /// Where the mods that everybody has are kept.
    folder: Option<GiftFolder>,
    /// What everybody has, as the server has told the last time.
    gifts: Vec<Prize>,
    /// What the player has won, as long as the server is there.
    own: Vec<Prize>,
    /// Every mod that has come, or nothing for one that does not or that this computer cannot use.
    mods: BTreeMap<GivenMod, Option<Arc<CarriedModification>>>,
    /// Those that are on their way.
    awaited: BTreeSet<GivenMod>,
    /// The mods of the player that the content has to be read with, in the order they are loaded.
    carried: Vec<Arc<CarriedModification>>,
}

/// A mod of the server, with what it can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct GivenMod {
    reach: CarriedReach,
    digest: PrizeDigest,
}

/// Whether some mods are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PrizeStep {
    /// All of them are, each one once, in the order they are loaded.
    Ready(Vec<Arc<CarriedModification>>),
    /// The server has to be asked for some, or has not answered yet.
    Waits(Vec<PrizeRequest>),
    /// One of them never comes.
    Lost,
}

impl GivenMod {
    const fn of(request: &PrizeRequest) -> Self {
        Self {
            reach: match request.owner {
                Some(_) => CarriedReach::Additions,
                None => CarriedReach::Everything,
            },
            digest: request.digest,
        }
    }
}

impl PrizeChest {
    /// Starts with what everybody had the last time.
    pub(super) fn new(folder: Option<GiftFolder>) -> Self {
        let kept = folder.as_ref().map(GiftFolder::read).unwrap_or_default();
        let mut chest = Self {
            folder,
            ..Self::default()
        };
        for (digest, files) in kept {
            let request = PrizeRequest { digest, owner: None };
            if let Some(carried) = usable(&request, files) {
                chest.gifts.push(Prize {
                    name: carried.id().to_string(),
                    digest,
                });
                chest.mods.insert(GivenMod::of(&request), Some(carried));
            }
        }
        chest.gather();
        chest
    }

    /// Learns what the server gives to everybody, those that it does not give any more being forgotten.
    pub(super) fn open(&mut self, gifts: Vec<Prize>) {
        if let Some(folder) = &self.folder {
            folder.retain(&gifts.iter().map(|gift| gift.digest).collect());
        }
        self.gifts = gifts;
    }

    /// Learns what the player has won, and gives what the server has to be asked for.
    pub(super) fn win(&mut self, own: Vec<Prize>, player: PublicKey) -> Vec<PrizeRequest> {
        // What has not come the last time may come now.
        self.mods.retain(|_, carried| carried.is_some());
        self.own = own;
        let gifts = self.gifts.iter().map(gift);
        let requests = gifts.chain(self.own.iter().map(|prize| won(prize, player)));
        let requests = requests.filter(|request| !self.mods.contains_key(&GivenMod::of(request)));
        let requests: Vec<_> = requests.collect();
        self.gather();
        self.ask(requests)
    }

    /// The server is away, without which nobody has what they have won.
    pub(super) fn leave(&mut self) {
        self.own.clear();
        self.awaited.clear();
        self.gifts = self.offered_gifts();
        self.gather();
    }

    /// Learns the files of a mod, or that they do not come.
    pub(super) fn receive(&mut self, request: &PrizeRequest, files: Option<PrizeFiles>) {
        let given = GivenMod::of(request);
        self.awaited.remove(&given);
        let carried = files.and_then(|files| {
            let carried = usable(request, files.clone())?;
            info!(id = %carried.id(), reach = ?given.reach, "a mod of the server has come");
            if request.owner.is_none() {
                self.keep(request.digest, files);
            }
            Some(carried)
        });
        if carried.is_none() {
            warn!(digest = %request.digest, "a mod of the server is not there");
        }
        self.mods.insert(given, carried);
        self.gather();
    }

    /// The mods of the player that the content has to be read with, in the order they are loaded.
    pub(super) fn carried(&self) -> &[Arc<CarriedModification>] {
        &self.carried
    }

    /// What everybody has, as far as this computer has it.
    pub(super) fn offered_gifts(&self) -> Vec<Prize> {
        self.offered(&self.gifts, gift)
    }

    /// What the player has won, which the others need to play with this computer.
    pub(super) fn offered_prizes(&self, player: PublicKey) -> Vec<Prize> {
        self.offered(&self.own, |prize| won(prize, player))
    }

    fn offered(&self, prizes: &[Prize], request: impl Fn(&Prize) -> PrizeRequest) -> Vec<Prize> {
        let is_there = |prize: &&Prize| self.get(&request(prize)).is_some();
        prizes.iter().filter(is_there).cloned().collect()
    }

    /// The mods that a game needs.
    pub(super) fn of_everybody(&mut self, content: &RoomContent) -> PrizeStep {
        let gifts = content.gifts.iter().map(gift);
        let prizes = content.prizes.iter().map(|(owner, prize)| won(prize, *owner));
        let mut ready = Vec::new();
        let mut missing = Vec::new();
        for request in gifts.chain(prizes) {
            match self.mods.get(&GivenMod::of(&request)) {
                Some(Some(carried)) => ready.push(Arc::clone(carried)),
                Some(None) => {
                    // The next game may have it.
                    self.mods.remove(&GivenMod::of(&request));
                    return PrizeStep::Lost;
                }
                None => missing.push(request),
            }
        }
        if missing.is_empty() {
            return PrizeStep::Ready(in_order(ready));
        }
        PrizeStep::Waits(self.ask(missing))
    }

    fn get(&self, request: &PrizeRequest) -> Option<&Arc<CarriedModification>> {
        self.mods.get(&GivenMod::of(request))?.as_ref()
    }

    /// Those that have not been asked for yet.
    fn ask(&mut self, mut requests: Vec<PrizeRequest>) -> Vec<PrizeRequest> {
        requests.retain(|request| self.awaited.insert(GivenMod::of(request)));
        requests
    }

    /// The mods are given once they are all there, for the content to be read once.
    fn gather(&mut self) {
        let gifts = self.gifts.iter().map(|prize| (CarriedReach::Everything, prize));
        let own = self.own.iter().map(|prize| (CarriedReach::Additions, prize));
        let mut carried = Vec::new();
        for (reach, prize) in gifts.chain(own) {
            let digest = prize.digest;
            match self.mods.get(&GivenMod { reach, digest }) {
                Some(known) => carried.extend(known.clone()),
                None => return,
            }
        }
        self.carried = in_order(carried);
    }

    /// Keeps a mod on the disk, in another thread since it may be long.
    fn keep(&self, digest: PrizeDigest, files: PrizeFiles) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let kept = Pending::start(THREAD, move || {
            let kept = files.pack().map_err(anyhow::Error::from);
            let kept = kept.and_then(|packed| Ok(folder.keep(&digest, &packed)?));
            if let Err(error) = kept {
                warn!(%digest, "a mod of the server is not kept: {error:#}");
            }
        });
        if let Err(error) = kept {
            warn!(%digest, "a mod of the server is not kept: {error}");
        }
    }
}

/// What the server is asked to have what it gives to everybody.
const fn gift(prize: &Prize) -> PrizeRequest {
    PrizeRequest {
        digest: prize.digest,
        owner: None,
    }
}

/// What the server is asked to have what somebody has won.
const fn won(prize: &Prize, owner: PublicKey) -> PrizeRequest {
    PrizeRequest {
        digest: prize.digest,
        owner: Some(owner),
    }
}

/// The mod that some files are, unless this computer cannot use it.
fn usable(request: &PrizeRequest, files: PrizeFiles) -> Option<Arc<CarriedModification>> {
    let carried = CarriedModification::new(files.0, GivenMod::of(request).reach);
    let carried = carried.inspect_err(|error| {
        warn!(digest = %request.digest, "a mod of the server cannot be used: {error}");
    });
    carried.ok().map(Arc::new)
}

/// Each mod once, those that can change everything first, then by identifier.
fn in_order(mut carried: Vec<Arc<CarriedModification>>) -> Vec<Arc<CarriedModification>> {
    let mut known = BTreeSet::new();
    carried.sort_by(|one, other| (one.reach(), one.id()).cmp(&(other.reach(), other.id())));
    carried.retain(|carried| known.insert(carried.id().clone()));
    carried
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::shared::VoiceLengths;

    const OWN: PublicKey = PublicKey::new([1; PublicKey::BYTES]);
    const OTHER: PublicKey = PublicKey::new([2; PublicKey::BYTES]);

    fn files(name: &str) -> PrizeFiles {
        let manifest = format!("id = '{name}'\nname = '{name}'\nversion = '1.0'");
        PrizeFiles([("mod.toml".to_owned(), manifest.into_bytes())].into())
    }

    fn prize(name: &str) -> Prize {
        Prize {
            name: name.to_owned(),
            digest: PrizeDigest::of(&files(name).pack().expect("few files")),
        }
    }

    fn names(carried: &[Arc<CarriedModification>]) -> Vec<String> {
        carried.iter().map(|carried| carried.id().to_string()).collect()
    }

    fn content(gifts: &[&str], prizes: &[(PublicKey, &str)]) -> RoomContent {
        RoomContent {
            edition: String::new(),
            voices: VoiceLengths::default(),
            gifts: gifts.iter().map(|name| prize(name)).collect(),
            prizes: prizes.iter().map(|(owner, name)| (*owner, prize(name))).collect(),
        }
    }

    #[test]
    fn the_mods_of_the_player_are_there_as_long_as_the_server_is() {
        let mut chest = PrizeChest::default();
        let requests = chest.win(vec![prize("star"), prize("eagle")], OWN);
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|request| request.owner == Some(OWN)));
        chest.receive(&requests[0], Some(files("star")));
        // The content is only read once everything has come.
        assert!(chest.carried().is_empty());
        chest.receive(&requests[1], Some(files("eagle")));
        assert_eq!(names(chest.carried()), ["eagle", "star"]);
        assert_eq!(chest.offered_prizes(OWN), [prize("star"), prize("eagle")]);

        chest.leave();
        assert!(chest.carried().is_empty() && chest.offered_prizes(OWN).is_empty());
        // The files are still there when the server comes back.
        assert!(chest.win(vec![prize("eagle")], OWN).is_empty());
        assert_eq!(names(chest.carried()), ["eagle"]);
    }

    #[test]
    fn what_everybody_has_stays_without_the_server() {
        let mut chest = PrizeChest::default();
        chest.open(vec![prize("comet"), prize("ghost")]);
        let requests = chest.win(vec![prize("star"), prize("comet")], OWN);
        let owners: Vec<_> = requests.iter().map(|request| request.owner).collect();
        assert_eq!(owners, [None, None, Some(OWN), Some(OWN)]);
        chest.receive(&requests[0], Some(files("comet")));
        // The server goes away before it has given everything.
        chest.leave();
        assert_eq!(names(chest.carried()), ["comet"]);
        assert_eq!(chest.carried()[0].reach(), CarriedReach::Everything);
        assert_eq!(chest.offered_gifts(), [prize("comet")]);

        // Whoever has won what everybody has gets nothing else, and what can change everything comes first.
        chest.open(vec![prize("comet")]);
        for request in chest.win(vec![prize("comet"), prize("attic")], OWN) {
            let name = if request.digest == prize("comet").digest {
                "comet"
            } else {
                "attic"
            };
            chest.receive(&request, Some(files(name)));
        }
        assert_eq!(names(chest.carried()), ["comet", "attic"]);
        assert_eq!(chest.carried()[0].reach(), CarriedReach::Everything);
    }

    #[test]
    fn what_everybody_has_is_there_before_the_server() {
        let path = std::env::temp_dir().join(format!("capsule_chest_{}", std::process::id()));
        let user = crate::settings::UserFolder::new(Some(path.clone())).expect("a folder");
        let packed = files("comet").pack().expect("few files");
        let kept = user.gifts().keep(&PrizeDigest::of(&packed), &packed);
        kept.expect("a written file");
        let mut chest = PrizeChest::new(Some(user.gifts()));
        assert_eq!(names(chest.carried()), ["comet"]);
        assert_eq!(chest.offered_gifts(), [prize("comet")]);
        // The server only has to be asked for what is new, and what it does not give any more goes away.
        chest.open(vec![prize("comet")]);
        assert!(chest.win(Vec::new(), OWN).is_empty());
        chest.open(Vec::new());
        assert!(chest.win(Vec::new(), OWN).is_empty());
        assert!(chest.carried().is_empty());
        assert!(PrizeChest::new(Some(user.gifts())).carried().is_empty());
        std::fs::remove_dir_all(path).expect("the folder of the test");
    }

    #[test]
    fn what_does_not_come_keeps_nothing_else_away() {
        let mut chest = PrizeChest::default();
        let own = vec![prize("star"), prize("eagle"), prize("ghost")];
        let requests = chest.win(own.clone(), OWN);
        chest.receive(&requests[0], Some(files("star")));
        chest.receive(&requests[1], Some(PrizeFiles::default()));
        chest.receive(&requests[2], None);
        assert_eq!(names(chest.carried()), ["star"]);
        assert_eq!(chest.offered_prizes(OWN), [prize("star")]);
        // It is asked for again the next time.
        assert_eq!(chest.win(own, OWN).len(), 2);
    }

    #[test]
    fn everybody_plays_with_the_mods_of_everybody() {
        let mut chest = PrizeChest::default();
        let own = chest.win(vec![prize("star")], OWN);
        chest.receive(&own[0], Some(files("star")));
        let everybody = content(&["comet"], &[(OWN, "star"), (OTHER, "star"), (OTHER, "eagle")]);
        let PrizeStep::Waits(requests) = chest.of_everybody(&everybody) else {
            panic!("nobody has the other ones yet");
        };
        let owners: Vec<_> = requests.iter().map(|request| request.owner).collect();
        assert_eq!(owners, [None, Some(OTHER)]);
        // The server is only asked once.
        assert_eq!(chest.of_everybody(&everybody), PrizeStep::Waits(Vec::new()));
        chest.receive(&requests[0], Some(files("comet")));
        chest.receive(&requests[1], Some(files("eagle")));
        let PrizeStep::Ready(carried) = chest.of_everybody(&everybody) else {
            panic!("everything is there");
        };
        assert_eq!(names(&carried), ["comet", "eagle", "star"]);
        // What the others have won is not for the player.
        assert_eq!(names(chest.carried()), ["star"]);
        let lost = content(&[], &[(OTHER, "ghost")]);
        let PrizeStep::Waits(requests) = chest.of_everybody(&lost) else {
            panic!("nobody has it yet");
        };
        chest.receive(&requests[0], None);
        assert_eq!(chest.of_everybody(&lost), PrizeStep::Lost);
    }
}
