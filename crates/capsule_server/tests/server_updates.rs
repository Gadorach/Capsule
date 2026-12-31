//! Copies of a small game that take its next release from the server, over the network of this computer only.

#[path = "server_updates/release_house.rs"]
mod release_house;
mod server_program;
#[path = "server_updates/tested_copy.rs"]
mod tested_copy;

use std::fs;
use std::thread::sleep;
use std::time::{Duration, Instant};

use capsule_server::settings::UpdateSettings;
use capsule_update::link::{UpdateLink, UpdateStep};
use release_house::{ReleaseHouse, noise};
use tested_copy::{TestedCopy, content, learn};

/// Bytes of the program of the small game.
const PROGRAM: usize = 3_000_000;
/// Time after which nothing more is told.
const QUIET_TIME: Duration = Duration::from_secs(4);
const FAST: UpdateSettings = UpdateSettings {
    downloads: 6,
    speed: 1_000_000,
};
const SLOW: UpdateSettings = UpdateSettings {
    downloads: 6,
    speed: 2000,
};

/// A server that has a second release, and a copy of the first one.
fn house(updates: UpdateSettings) -> (ReleaseHouse, TestedCopy) {
    let house = ReleaseHouse::new(updates);
    house.write(&[
        ("capsule.exe", &noise(1, PROGRAM)),
        ("content/a.toml", b"a = 1"),
        ("content/definitions/retouches/title.toml", b"x = 1"),
        ("mods/gone/mod.toml", b"gone"),
    ]);
    house.release("2026.12.30.1");
    let copy = house.copy();
    house.write(&[
        ("capsule.exe", &noise(2, PROGRAM)),
        ("content/a.toml", b"a = 2"),
        ("content/definitions/retouches/title.toml", b"x = 2"),
        ("mods/new/mod.toml", b"new"),
        ("mods/new/content/empty.toml", b""),
    ]);
    fs::remove_dir_all(house.game().join("mods/gone")).expect("a folder");
    house.release("2026.12.30.2");
    (house, copy)
}

fn offered(link: &UpdateLink, is_again: bool) -> u64 {
    learn(link, |news| match news.step {
        UpdateStep::Offered { size } if news.has_failed == is_again => Some(size),
        _ => None,
    })
}

#[track_caller]
fn wait_until_ready(link: &UpdateLink) {
    learn(link, |news| (news.step == UpdateStep::Ready).then_some(()));
}

#[track_caller]
fn wait_until_cut(link: &UpdateLink, least: u64) {
    learn(link, |news| match news.step {
        UpdateStep::Downloading { received, .. } => (received > least).then_some(()),
        _ => None,
    });
}

#[test]
fn a_copy_becomes_the_next_release() {
    let (mut house, copy) = house(FAST);
    house.open();
    fs::write(copy.folder.join("mods/own.toml"), "own").expect("a file");
    let link = copy.look(house.source());
    assert!(offered(&link, false) >= PROGRAM as u64);
    link.download();
    wait_until_ready(&link);
    link.place();
    let program = learn(&link, |news| match &news.step {
        UpdateStep::Placed(program) => Some(program.clone()),
        _ => None,
    });
    assert_eq!(program, copy.folder.join("capsule.exe"));
    let mut expected = content(&house.game());
    expected.insert("mods/own.toml".to_owned(), b"own".to_vec());
    expected.insert("capsule.old.exe".to_owned(), noise(1, PROGRAM));
    assert!(copy.content() == expected);

    // The next start only cleans, since there is nothing newer.
    let link = copy.look(house.source());
    let start = Instant::now();
    while copy.folder.join("capsule.old.exe").exists() {
        assert!(start.elapsed() < QUIET_TIME, "the former program stays");
        sleep(Duration::from_millis(20));
    }
    sleep(QUIET_TIME);
    assert_eq!(link.news(), None);
}

#[test]
fn what_has_come_is_not_downloaded_again() {
    let (mut house, copy) = house(SLOW);
    house.open();
    let link = copy.look(house.source());
    let whole = offered(&link, false);
    link.download();
    wait_until_cut(&link, 500_000);
    // The player goes in the middle.
    drop(link);
    let before = copy.content();
    let link = copy.look(house.source());
    let left = offered(&link, false);
    assert!(left <= whole - 500_000, "{left} of {whole}");
    link.download();
    wait_until_cut(&link, 500_000);
    // The server stops in the middle.
    house.close();
    let last = offered(&link, true);
    assert!(last <= left - 500_000, "{last} of {left}");
    assert!(copy.content() == before);
    house.open();
    link.download();
    wait_until_ready(&link);

    // The release waits for the next start, even when nobody answers.
    drop(link);
    let nobody = "00".repeat(32);
    let link = copy.look(house.source_of(&nobody));
    wait_until_ready(&link);
    link.place();
    learn(&link, |news| {
        matches!(news.step, UpdateStep::Placed(_)).then_some(())
    });
    let mut now = copy.content();
    now.remove("capsule.old.exe");
    assert!(now == content(&house.game()));
}

#[test]
fn a_file_that_is_not_the_right_one_is_refused() {
    let (mut house, copy) = house(FAST);
    let last = house.releases().last().expect("a release");
    let release = last.values().next().expect("a release");
    let file = release.files["capsule.exe"];
    let packed = house.releases().packed(&file.digest);
    let mut bytes = fs::read(&packed).expect("a packed file");
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    fs::write(&packed, bytes).expect("a file");
    house.open();
    let before = copy.content();
    let link = copy.look(house.source());
    offered(&link, false);
    link.download();
    offered(&link, true);
    link.place();
    sleep(Duration::from_millis(500));
    assert!(copy.content() == before);
    assert!(!copy.folder.join("update/files/capsule.exe").exists());
}

#[test]
fn nothing_is_told_without_a_newer_release() {
    let (mut house, copy) = house(FAST);
    let last = house.copy();
    house.open();
    let development = house.copy();
    fs::remove_file(development.folder.join("version.toml")).expect("a file");
    let nobody = "00".repeat(32);
    let start = Instant::now();
    let links = [
        copy.look(house.source_of(&nobody)),
        last.look(house.source()),
        development.look(house.source()),
    ];
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "a copy waits for the server"
    );
    sleep(QUIET_TIME);
    assert!(links.iter().all(|link| link.news().is_none()));
    let start = Instant::now();
    drop(links);
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "a copy waits for the server"
    );
}

#[test]
fn several_copies_wait_for_their_turn() {
    let (mut house, first) = house(UpdateSettings { downloads: 2, ..FAST });
    house.open();
    let list = fs::read(first.folder.join("version.toml")).expect("a file");
    let mut copies = vec![first];
    for _ in 0..6 {
        let copy = house.copy();
        // An older release that has lost all its files.
        fs::write(copy.folder.join("version.toml"), &list).expect("a file");
        fs::remove_file(copy.folder.join("capsule.exe")).expect("a file");
        copies.push(copy);
    }
    let links: Vec<_> = copies.iter().map(|copy| copy.look(house.source())).collect();
    for link in &links {
        offered(link, false);
        link.download();
    }
    for link in &links {
        wait_until_ready(link);
    }
}
