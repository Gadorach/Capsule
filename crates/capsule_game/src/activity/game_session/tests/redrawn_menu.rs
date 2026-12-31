use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;

use super::played_session::PlayedSession;
use crate::tested_discs::discs;

const WINDOW: [u32; 2] = [640, 360];
/// What leads from the main menu to the settings, with the ticks that each button is given.
const WAY: [(ScreenButton, usize); 3] = [
    (ScreenButton::Right, 12),
    (ScreenButton::Up, 12),
    (ScreenButton::Confirm, 80),
];
/// What changes settings once there, and the ticks that are looked at after each.
const CHANGES: [ScreenButton; 4] = [
    ScreenButton::Right,
    ScreenButton::Right,
    ScreenButton::Left,
    ScreenButton::Left,
];
const LOOKED: usize = 4;
/// Difference of a channel that is seen, and the largest share of a picture that is like neither of its two ticks.
const SEEN: u8 = 48;
const MOST_STRANGE: f64 = 0.012;

/// Share of the pixels of a picture that are far from those of two others.
fn strangeness(picture: &[u8], others: [&[u8]; 2]) -> f64 {
    let is_far = |place: usize, other: &[u8]| {
        let channels = picture[place..place + 3].iter().zip(&other[place..place + 3]);
        channels
            .into_iter()
            .any(|(&own, &other)| own.abs_diff(other) > SEEN)
    };
    let places = (0..picture.len()).step_by(4);
    let far = places.filter(|&place| others.iter().all(|other| is_far(place, other)));
    far.count() as f64 / (picture.len() / 4) as f64
}

/// Changes what a menu shows, once there, and looks at what is between the ticks.
fn look_at(screen: &str, way: &[(ScreenButton, usize)]) {
    for disc in discs() {
        let mut game = PlayedSession::new(&disc, screen, 1).expect("a game");
        let press = |game: &mut PlayedSession, button, ticks| {
            for tick in 0..ticks {
                let buttons: &[_] = if tick == 0 { &[button] } else { &[] };
                game.advance(buttons).expect("a game that goes on");
            }
        };
        press(&mut game, ScreenButton::Detail, 200);
        for &(button, ticks) in way {
            press(&mut game, button, ticks);
        }
        let shown = |game: &mut PlayedSession, share| {
            let picture = game.draw_in(WINDOW, share);
            game.pixels(&picture)
        };
        let mut before = shown(&mut game, 1.0);
        let mut most = 0.0_f64;
        for button in CHANGES {
            for tick in 0..LOOKED {
                press(&mut game, button, usize::from(tick == 0));
                if tick > 0 {
                    game.advance(&[]).expect("a game that goes on");
                }
                let after = shown(&mut game, 1.0);
                let between = shown(&mut game, 0.5);
                most = most.max(strangeness(&between, [&before, &after]));
                before = after;
            }
        }
        assert!(most < MOST_STRANGE, "{most}");
    }
}

#[test]
fn nothing_slides_through_the_settings_when_one_changes() {
    look_at("title", &WAY);
}

#[test]
fn nothing_slides_through_the_online_menu_either() {
    look_at("online", &[]);
}
