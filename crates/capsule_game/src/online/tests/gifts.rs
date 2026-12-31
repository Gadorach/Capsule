//! A borg that the server gives to everybody, which nobody has to look for.

use std::collections::BTreeMap;

use capsule_content::library::ContentLibrary;
use capsule_network::service::PrizeFiles;
use capsule_server::prize::PrizeShelf;

use super::computer::starts;
use super::pilot::{go_through_menus, meet};
use super::tested_meeting::TestedMeeting;
use super::tested_server::TestedServer;
use crate::input::ControlState;
use crate::settings::UserFolder;
use crate::tested_discs::discs;
use crate::tested_prize::carrying;

/// The mod, which has given its name to its borg and to the mission that brings it.
const GIFT: &str = "g_blue";
/// Folder of the mods of the server, next to the content of the game.
const FOLDER: &str = "server_mods";
/// Seconds of the battles that count for the server, which nobody plays here.
const BATTLE_SECONDS: u32 = 30;
/// Ticks both players play.
const TICKS: u32 = 200;

/// The files of the mod.
fn files(library: &ContentLibrary) -> BTreeMap<String, Vec<u8>> {
    let folder = library.paths.content.with_file_name(FOLDER);
    let shelf = PrizeShelf::read(&folder).expect("the mods of the server");
    let packed = &shelf.get(GIFT).expect("the mod").packed;
    PrizeFiles::unpack(packed).expect("its files").0
}

fn has_gift(library: &ContentLibrary) -> bool {
    library.borgs.keys().any(|id| id.as_str() == GIFT)
        && library.missions.keys().any(|id| id.as_str() == GIFT)
}

#[test]
fn everybody_has_the_borg_of_the_server_without_doing_anything() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let library = starts([&disc; 2], meeting.choice())[0].library();
        assert!(!has_gift(&library));
        let server = TestedServer::giving(GIFT, &meeting, BATTLE_SECONDS, &files(&library));
        let folder = UserFolder::new(Some(meeting.folder("player"))).expect("a folder");
        let choice = server.choice().clone();
        let [first, second] = starts([&disc; 2], &choice);
        let mut computers = [first.turned_on().remembers(&choice, &folder), second.turned_on()];
        go_through_menus(&mut computers, |computers| {
            computers.iter().all(|computer| !computer.prizes().is_empty())
        });
        let own = computers[0].prizes().to_vec();
        assert_eq!(own, computers[1].prizes());
        assert!(has_gift(&carrying(&library, &own)));

        // The players share it before either of them has read their own content again.
        meet(&mut computers);
        for _ in 0..TICKS {
            let digests = computers.each_mut().map(|computer| {
                let side = computer.shared().expect("the shared game");
                side.run(ControlState::default()).expect("a tick");
                assert!(has_gift(side.session().library()));
                side.session().digest()
            });
            assert_eq!(digests[0], digests[1]);
        }

        // It is still there the next time, before the server answers and when it does not.
        drop(server);
        let later = first.turned_on().remembers(meeting.choice(), &folder);
        assert_eq!(later.prizes(), own);
    }
}
