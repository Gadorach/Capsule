use capsule_model::scene::ScreenPart;
use capsule_rehearsal::game::memory::word;

use super::computer::{ComputerStart, SharedSide, starts};
use super::pilot::{Hand, meet};
use super::same_game::plays;
use super::tested_meeting::TestedMeeting;
use crate::tested_discs::discs;

/// Ticks before the battle at most, then those it has been played for when it is seen.
const LONGEST_WAY: u32 = 6_000;
const FOUGHT_TICKS: u32 = 300;
/// The windows, which only have to be drawn.
const WINDOW: [u32; 2] = [320, 180];

#[test]
fn each_player_sees_the_battle_on_the_whole_screen() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let starts = starts([&disc; 2], meeting.choice());
        let mut computers = starts.map(|start| {
            ComputerStart {
                window: WINDOW,
                ..start
            }
            .turned_on()
        });
        meet(&mut computers);
        let mut hands = [Hand::new(3), Hand::new(4)];
        let mut fought = 0;
        for tick in 0..LONGEST_WAY {
            for (place, (computer, hand)) in computers.iter_mut().zip(&mut hands).enumerate() {
                let side = computer.shared().expect("the shared game");
                let state = plays(side, place, hand, tick);
                side.run(state)
                    .unwrap_or_else(|end| panic!("tick {tick}: {end:?}"));
            }
            let is_fighting = |side: &SharedSide| word(side.memory(), &["lead", "state"]) == "playing";
            fought += u32::from(is_fighting(computers[0].shared().expect("the shared game")));
            if fought == FOUGHT_TICKS {
                break;
            }
        }
        assert_eq!(fought, FOUGHT_TICKS, "the battle starts");
        for (place, computer) in computers.iter_mut().enumerate() {
            let side = computer.shared().expect("the shared game");
            let view = side.session().battle().expect("the battle");
            let seats = view.report().seats;
            let seen = view.parts().into_iter();
            let seen: Vec<_> = seen.map(|(seat, part)| (seats[seat].port, part)).collect();
            assert_eq!(seen, [(Some(place), ScreenPart::WHOLE)]);
        }
        let [first, second] = computers.each_mut().map(|computer| computer.pixels());
        assert!(first != second, "each player has their own view");
    }
}
