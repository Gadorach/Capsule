//! The closed page of desktop's Online board, with offline room checks
//! in Debug. No account, player file or network connection is required.
use super::*;
mod board;
pub(super) use board::Board;

pub(super) enum Action {
    Back,
    Quit,
    #[cfg(any(vita_debugger, feature = "preview"))]
    Check(room_check::Mode),
}

#[cfg(any(vita_debugger, feature = "preview"))]
const CHECKS: &[(&str, &str, room_check::Mode)] = &[
    (
        "Host view",
        "Two simulated players. Watch Player 1.",
        room_check::Mode::First,
    ),
    (
        "Guest view",
        "Two simulated players. Watch Player 2.",
        room_check::Mode::Second,
    ),
    (
        "Join in progress",
        "Replay missed inputs as a spectator.",
        room_check::Mode::Join,
    ),
];

#[cfg(any(vita_debugger, feature = "preview"))]
const BACK: usize = CHECKS.len();
#[cfg(not(any(vita_debugger, feature = "preview")))]
const BACK: usize = 0;

fn bounds(row: usize) -> [f32; 4] {
    [337., 252. + row as f32 * 43., 286., 40.]
}

#[derive(Default)]
struct Touch {
    held: bool,
    start: Option<usize>,
}

impl Touch {
    fn read(&mut self, row: &mut usize, point: Option<[f32; 2]>, buttons: u32) -> u32 {
        if buttons != 0 {
            self.start = None;
            self.held = point.is_some();
            return buttons;
        }
        if let Some([x, y]) = point {
            let hit = if (145. ..280.).contains(&x) && y >= 501. {
                Some(BACK)
            } else {
                (0..=BACK).find(|&i| {
                    let [left, top, w, h] = bounds(i);
                    (left..left + w).contains(&x) && (top..top + h).contains(&y)
                })
            };
            if !self.held {
                self.start = hit;
                self.held = true;
            } else if hit != self.start {
                self.start = None;
            }
            if let Some(i) = hit {
                *row = i;
            }
        } else {
            self.held = false;
            if self.start.take() == Some(*row) {
                return CROSS;
            }
        }
        0
    }
}

pub(super) fn run(pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>, row: &mut usize) -> Result<Action> {
    let mut repeat = Repeat::default();
    let mut touch = Touch::default();
    let mut board = Board::new()?;
    #[cfg(all(vita_debugger, feature = "server-test"))]
    checkpoint!("Online: opening, server test={}", board.server_test);
    Fade::Black(32).enter(ui, |ui, _| {
        board.draw(ui, *row);
        Ok(())
    })?;
    loop {
        ui.begin();
        board.draw(ui, *row);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("online") {
            screenshot(ui, &format!("online-{row}.ppm"))?;
        }
        ui.finish();
        pad.read();
        let previous = *row;
        let mut xy = [0.; 2];
        let point = (unsafe { desk::menu_pointer(xy.as_mut_ptr()) } != 0).then_some(xy);
        let keys = touch.read(row, point, pad.pressed | repeat.read(pad));
        if keys & QUIT != 0 {
            return Ok(Action::Quit);
        }
        #[cfg(all(vita_debugger, feature = "server-test"))]
        let server = board.server_test;
        let mut leave = |ui: &mut Ui, row| {
            Fade::Black(32).leave(ui, |ui, _| {
                board.draw(ui, row);
                Ok(())
            })
        };
        #[cfg(all(vita_debugger, feature = "server-test"))]
        if keys & TRIANGLE != 0 && server {
            audio.sound(122);
            leave(ui, *row)?;
            if let Some(action) = check_server(pad, ui, audio)? {
                return Ok(action);
            }
            Fade::Black(32).enter(ui, |ui, _| {
                board.draw(ui, *row);
                Ok(())
            })?;
            repeat = Repeat::default();
            continue;
        }
        *row = wrap(
            *row,
            i32::from(keys & DOWN != 0) - i32::from(keys & UP != 0),
            BACK + 1,
        );
        if previous != *row {
            audio.sound(119);
        }
        if keys & CIRCLE != 0 || *row == BACK && keys & (CROSS | START) != 0 {
            audio.sound(123);
            leave(ui, *row)?;
            checkpoint!("Online: returning to desk");
            return Ok(Action::Back);
        }
        #[cfg(any(vita_debugger, feature = "preview"))]
        if keys & SQUARE != 0 && *row < 2 {
            audio.sound(122);
            leave(ui, *row)?;
            return Ok(Action::Check(if *row == 0 {
                room_check::Mode::PlayFirst
            } else {
                room_check::Mode::PlaySecond
            }));
        }
        #[cfg(any(vita_debugger, feature = "preview"))]
        if keys & (CROSS | START) != 0 {
            audio.sound(122);
            leave(ui, *row)?;
            return Ok(Action::Check(CHECKS[*row].2));
        }
    }
}

#[cfg(all(vita_debugger, feature = "server-test"))]
use crate::server_test::TEST_ADDRESS;

#[cfg(all(vita_debugger, feature = "server-test"))]
fn check_server(pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<Option<Action>> {
    use crate::server_test::{Check, Server};
    let mut check: Option<Check> = None;
    let mut result = None;
    let mut last = "";
    let mut controller = true;
    let mut arriving = true;
    loop {
        let status = if let Some(status) = result {
            status
        } else if let Some(active) = &mut check {
            match active.step() {
                Ok(false) => active.status(),
                Ok(true) => {
                    result = Some(active.status());
                    check = None;
                    audio.sound(124);
                    continue;
                }
                Err(e) => {
                    checkpoint!("Server test: {e:#}");
                    result = Some("Could not verify the test server. See debug.log.");
                    check = None;
                    audio.sound(125);
                    continue;
                }
            }
        } else {
            "Use a temporary account on the local test server?"
        };
        if last != status {
            checkpoint!("Server test: {status}");
            last = status;
        }
        let draw = |ui: &mut Ui, _: u32| -> Result<()> {
            ui.overlay([5, 23, 46, 255]);
            ui.centred(480., 135., 42., "CAPSULE SERVER TEST", GOLD);
            ui.centred(480., 231., 30., status, WHITE);
            let hint = if check.is_some() {
                "Circle   Cancel"
            } else if result.is_some() {
                "Cross or Circle   Back"
            } else {
                ui.centred(
                    480.,
                    285.,
                    25.,
                    "L / Left   Host battle test      R / Right   Join battle test",
                    GOLD,
                );
                ui.centred(
                    480.,
                    395.,
                    23.,
                    if controller {
                        "Square   Controller: Vita"
                    } else {
                        "Square   Controller: simulated"
                    },
                    WHITE,
                );
                "Cross   Test connection only     Circle   Back"
            };
            ui.centred(480., 341., 25., hint, BLUE);
            Ok(())
        };
        if std::mem::take(&mut arriving) {
            Fade::Black(32).enter(ui, draw)?;
        }
        ui.begin();
        draw(ui, 0)?;
        ui.finish();
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(Some(Action::Quit));
        }
        if pad.pressed & CIRCLE != 0 || result.is_some() && pad.pressed & CROSS != 0 {
            Fade::Black(32).leave(ui, draw)?;
            return Ok(None);
        }
        if check.is_none() && result.is_none() {
            if pad.pressed & SQUARE != 0 {
                controller = !controller;
                audio.sound(119);
                continue;
            }
            if pad.pressed & (L | R | LEFT | RIGHT) != 0 {
                audio.sound(122);
                Fade::Black(32).leave(ui, draw)?;
                return Ok(Some(Action::Check(room_check::Mode::Server {
                    guest: pad.pressed & (R | RIGHT) != 0,
                    controller,
                })));
            }
        }
        if check.is_none() && pad.pressed & CROSS != 0 {
            match Server::requested().and_then(Check::start) {
                Ok(c) => check = Some(c),
                Err(e) => {
                    checkpoint!("Server test: {e:#}");
                    result = Some("Could not start the test. See debug.log.");
                    audio.sound(125);
                }
            }
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
impl Menu {
    pub(super) fn exercise_online(
        &mut self,
        game: &Game,
        pad: &mut Pad,
        desk: &mut desk::Desk,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
    ) -> Result<()> {
        if pad.script.is_none() {
            ensure!(
                crate::campaign::save_root().is_none(),
                "Use in-memory players for the Online preview"
            );
            pad.script = Some([0, DOWN, 0, CROSS, 0, START].into());
            ensure!(
                self.select_player(game, pad, ui, audio) == Some(true) && self.player == 1,
                "Missing player 2"
            );
            ui.begin();
            desk.show(449., Some(0))?;
            screenshot(ui, "online-desk.ppm")?;
            ui.finish();
            let mut keys = std::collections::VecDeque::from([0, LEFT, 0, LEFT, 0, UP, 0, DOWN, 0, CROSS]);
            for seat in 0..3 {
                if seat != 0 {
                    keys.extend([0, DOWN]);
                }
                keys.extend([0, CROSS]);
                keys.extend(std::iter::repeat_n(0, crate::room::TICKS as usize));
                keys.extend([CROSS, 0]);
                if seat < 2 {
                    keys.push_back(SQUARE);
                    keys.extend((1..=crate::room::TICKS).map(|tick| match tick {
                        1..=3 | 170..=190 | 350..=357 => SQUARE,
                        210..=220 => CIRCLE,
                        240 | 285 => START,
                        275 => DOWN,
                        417..=421 => CROSS,
                        _ => 0,
                    }));
                    keys.extend([CROSS, 0]);
                }
            }
            // Cancel a late join during catch-up, then close Online.
            keys.extend([CROSS, 0, CIRCLE, 0, DOWN, 0, CIRCLE, 0, QUIT]);
            pad.script = Some(keys);
        } else {
            ensure!(
                self.page == Some(Page::Online) && self.selected == desk::ONLINE,
                "Lost Online selection"
            );
            ensure!(
                self.story.as_ref().and_then(story::Session::collection).is_some() && self.player == 1,
                "Lost player"
            );
            ensure!(
                game.library.screens.keys().all(|k| k.as_str() != "online_battle"),
                "Room still loaded"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closed_account_actions_ignore_taps_and_the_footer_returns() {
        let mut touch = Touch::default();
        let mut row = 0;
        for y in [115., 158.] {
            touch.read(&mut row, Some([480., y]), 0);
            assert_eq!(touch.read(&mut row, None, 0), 0);
        }
        touch.read(&mut row, Some([202., 522.]), 0);
        assert_eq!(touch.read(&mut row, None, 0), CROSS);
        assert_eq!(row, BACK);
    }
    #[test]
    fn release_selects_only_the_original_online_row() {
        let mut touch = Touch::default();
        let mut row = 0;
        for i in 0..=BACK {
            let [x, y, ..] = bounds(i);
            let point = Some([x + 20., y + 20.]);
            assert_eq!(touch.read(&mut row, point, 0), 0);
            assert_eq!(row, i);
            assert_eq!(touch.read(&mut row, None, 0), CROSS);
            assert_eq!(touch.read(&mut row, None, 0), 0);
            touch.read(&mut row, point, 0);
            touch.read(&mut row, Some([0., 0.]), 0);
            assert_eq!(touch.read(&mut row, None, 0), 0);
            touch.read(&mut row, point, 0);
            assert_eq!(touch.read(&mut row, point, CIRCLE), CIRCLE);
            assert_eq!(touch.read(&mut row, None, 0), 0);
        }
    }
}
