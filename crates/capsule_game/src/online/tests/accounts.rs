//! How a player goes online with an account.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use capsule_rehearsal::game::memory::{list, part, word};
use capsule_screen::input::ScreenButton;
use glam::Vec2;

use super::computer::{Computer, ComputerStart, starts};
use super::pilot::{Action, NAMES, PASSWORD, Part, chosen};
use super::tested_meeting::TestedMeeting;
use crate::settings::UserFolder;
use crate::tested_discs::discs;

/// Longest time a player needs for anything in the menus, on a computer that does much else.
const PATIENCE: Duration = Duration::from_secs(120);
/// Time between two ticks of the menus.
const REST: Duration = Duration::from_micros(200);

fn computer(disc: &Path, meeting: &TestedMeeting) -> Computer {
    let [start, _] = starts([disc; 2], meeting.choice());
    start.turned_on()
}

/// Lets something go on in the menus until something happens.
fn goes_until(
    computer: &mut Computer,
    is_done: impl Fn(&Computer) -> bool,
    mut goes: impl FnMut(&mut Computer, u32),
) {
    let start = Instant::now();
    for tick in 0.. {
        if is_done(computer) {
            return;
        }
        goes(computer, tick);
        assert!(
            start.elapsed() < PATIENCE,
            "nothing happens: {:#?}",
            computer.memory()
        );
        thread::sleep(REST);
    }
}

/// Lets the player act until something happens.
fn acts_until(computer: &mut Computer, part: Part, is_done: impl Fn(&Computer) -> bool) {
    goes_until(computer, is_done, |computer, tick| computer.acts(part, tick));
}

/// Waits until something happens.
fn waits_until(computer: &mut Computer, is_done: impl Fn(&Computer) -> bool) {
    goes_until(computer, is_done, |computer, _| computer.run_own(None));
}

/// Presses a button, or none, then waits for what it does.
fn press(computer: &mut Computer, button: Option<ScreenButton>, ticks: u32) {
    computer.run_own(button.map(Action::Presses));
    for _ in 0..ticks {
        computer.run_own(None);
    }
}

fn is_on(page: &'static str) -> impl Fn(&Computer) -> bool {
    move |computer| word(computer.memory(), &["page"]) == page
}

#[test]
fn nobody_signs_in_without_any_meeting_place() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let [start, _] = starts([&disc; 2], meeting.choice());
        let mut computer = ComputerStart {
            meeting: None,
            ..start
        }
        .turned_on();
        press(&mut computer, None, 60);
        assert_eq!(word(computer.memory(), &["page"]), "closed");
        let lines = list(computer.memory(), &["board", "lines"]);
        assert!(
            lines
                .iter()
                .all(|line| part(line, &["is_open"]).as_bool() == Ok(false))
        );
    }
}

#[test]
fn a_computer_remembers_the_account_but_not_the_password() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let folder = UserFolder::new(Some(meeting.folder("player"))).expect("a folder");
        let mut first = computer(&disc, &meeting).remembers(meeting.choice(), &folder);
        acts_until(&mut first, Part::new(0), is_on("lobby"));
        let party = list(first.memory(), &["known", "party"]);
        assert_eq!(
            party
                .iter()
                .map(|member| word(member, &["name"]))
                .collect::<Vec<_>>(),
            [NAMES[0]]
        );
        drop(first);
        let written =
            std::fs::read_to_string(meeting.folder("player").join("account.toml")).expect("the account");
        assert!(!written.contains(PASSWORD));
        let mut second = computer(&disc, &meeting).remembers(meeting.choice(), &folder);
        waits_until(&mut second, is_on("lobby"));
    }
}

#[test]
fn the_cards_are_left_for_the_lines_after_the_mouse() {
    /// How many places are pointed at along each side of the picture.
    const PLACES: i16 = 24;
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let mut player = computer(&disc, &meeting);
        acts_until(&mut player, Part::new(0), is_on("lobby"));
        press(&mut player, None, 30);
        let share = |place: i16| f32::from(2 * place - PLACES) / f32::from(PLACES);
        let mut places = (0..PLACES).flat_map(|row| (0..PLACES).map(move |column| (column, row)));
        let is_found = places.any(|(column, row)| {
            player.points(Vec2::new(share(column), share(row)));
            press(&mut player, None, 1);
            chosen(player.memory()).starts_with("free ")
        });
        assert!(is_found, "no card is under the mouse");
        press(&mut player, Some(ScreenButton::Right), 1);
        let line = chosen(player.memory());
        assert!(
            !line.starts_with("free ") && !line.starts_with("member "),
            "{line}"
        );
    }
}

/// Moves the mouse a little over the button that is chosen, if one is.
fn trembles(computer: &Computer, tick: u32) {
    /// Half of the picture, in the units of the board.
    const HALF: Vec2 = Vec2::new(320.0, 240.0);
    let memory = computer.memory();
    let line = part(memory, &["board", "line"]).as_int();
    let zones = list(memory, &["board", "zones"]);
    let zone = zones
        .iter()
        .find(|zone| word(zone, &["act"]) == "button" && part(zone, &["place"]).as_int() == line);
    if let Some(zone) = zone {
        let middle = list(zone, &["middle"]);
        let at = |axis: usize| middle[axis].as_float().expect("a number");
        let shake = Vec2::splat(f32::from(tick.is_multiple_of(2)));
        computer.points((Vec2::new(at(0), at(1)) + shake) / HALF);
    }
}

#[test]
fn the_mouse_goes_on_while_the_page_changes() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let mut player = computer(&disc, &meeting);
        goes_until(&mut player, is_on("lobby"), |player, tick| {
            trembles(player, tick);
            player.acts(Part::new(0), tick);
        });
    }
}

#[test]
fn a_wrong_password_is_written_again() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let mut first = computer(&disc, &meeting);
        acts_until(&mut first, Part::new(0), is_on("lobby"));
        let mut second = computer(&disc, &meeting);
        let signs_in = Part {
            place: 0,
            entrance: "sign_in",
        };
        acts_until(&mut second, signs_in, |computer| {
            chosen(computer.memory()) == "password"
        });
        second.run_own(Some(Action::Writes("another password\n".to_owned())));
        waits_until(&mut second, |computer| {
            !word(computer.memory(), &["known", "trouble", "reason"]).is_empty()
        });
        let memory = second.memory();
        assert_eq!(word(memory, &["known", "trouble", "reason"]), "wrong_password");
        assert_eq!(word(memory, &["page"]), "form");
        assert_eq!(word(memory, &["form", "written", "name"]), NAMES[0]);
        assert_eq!(word(memory, &["form", "written", "password"]), "");
        assert_eq!(chosen(memory), "password");
        // The right one is accepted, and the other computer is no longer online.
        acts_until(&mut second, signs_in, is_on("lobby"));
        acts_until(&mut first, Part::new(0), is_on("away"));
        assert_eq!(
            word(first.memory(), &["known", "trouble", "reason"]),
            "used_elsewhere"
        );
    }
}

#[test]
fn a_name_is_written_without_any_keyboard() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let mut computer = computer(&disc, &meeting);
        acts_until(&mut computer, Part::new(0), is_on("form"));
        press(&mut computer, None, 40);
        press(&mut computer, Some(ScreenButton::Confirm), 60);
        for _ in 0..3 {
            press(&mut computer, Some(ScreenButton::Confirm), 4);
        }
        press(&mut computer, Some(ScreenButton::Start), 120);
        let written = word(computer.memory(), &["form", "written", "name"]);
        assert_eq!(written.chars().count(), 3, "{written}");
        assert_eq!(chosen(computer.memory()), "password");
        // Nothing is written, and the player comes back to the same field.
        press(&mut computer, Some(ScreenButton::Confirm), 60);
        press(&mut computer, Some(ScreenButton::Cancel), 60);
        assert_eq!(chosen(computer.memory()), "password");
    }
}
