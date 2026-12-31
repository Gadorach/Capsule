use capsule_update::link::UpdateNews;
use capsule_update::release::VersionNumber;
use egui::{Pos2, Rect, Vec2};

use super::{HomeAct, HomeButton, HomePlace, draw_refusal, draw_update, refusal_height};
use crate::interface::InterfaceTexts;
use crate::launcher::drawing::{Brush, ButtonState, Side, Words, draw_button, draw_corners};
use crate::launcher::look::Lettering;
use crate::launcher::{DiscState, LauncherInput, StartProblem};

/// The first page: what the player can do before the game, and what they are told of the disc and of the next version.
#[derive(Debug, Clone, Default)]
pub struct HomePage {
    /// What the player has chosen, unless it is the first button.
    chosen: Option<HomeButton>,
}

/// What the first page tells.
#[derive(Debug, Clone, Copy)]
pub struct HomeContent<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// What becomes of the disc.
    pub disc: &'a DiscState,
    /// Why the last disc could not be used.
    pub problem: Option<&'a StartProblem>,
    /// What there is to tell of the next version.
    pub news: Option<&'a UpdateNews>,
    /// Version of the game, if this copy has one.
    pub version: Option<VersionNumber>,
    /// How loud the game is, in percent.
    pub volume: u8,
    /// How much its name is seen, from 0 to 1, a room that has it being behind the page otherwise.
    pub logo: f32,
    /// How far on its way out the page is, from 0 to 1.
    pub gone: f32,
}

impl HomePage {
    /// Draws the page, and gives what the player does.
    pub fn show(&mut self, brush: Brush, input: LauncherInput, content: HomeContent) -> Option<HomeAct> {
        let HomeContent {
            texts,
            disc,
            problem,
            news,
            version,
            volume,
            logo,
            gone,
        } = content;
        let told_disc = match disc {
            DiscState::Unknown => "",
            DiscState::Loading => texts.interface("loading"),
            DiscState::Ready { game_id } => texts.disc(game_id).unwrap_or(game_id),
        };
        let version = version.map(|version| version.short()).unwrap_or_default();
        let own = HomeButton::own(disc, problem.is_some());
        let sizes = &brush.look.sizes.home;
        let words = |place: usize| if place == 0 { &sizes.first } else { &sizes.other };
        let heights: f32 = (0..own.len()).map(|place| words(place).height).sum();
        let gaps = sizes.gap * (own.len() - 1) as f32;
        let told = match (problem, disc) {
            (Some(problem), _) => Some(problem.lines(texts)),
            (None, DiscState::Unknown) => {
                Some([texts.interface("disc_editions"), texts.interface("disc_formats")])
            }
            (None, _) => None,
        };
        let refusal = told.map_or(0.0, |told| refusal_height(brush, sizes.width, told));
        let over = if told.is_some() {
            refusal + brush.look.sizes.refusal.gap
        } else {
            0.0
        };
        let place = HomePlace::new(brush, over + heights + gaps);
        brush.faded(logo).logo(place.logo);
        let brush = brush.faded(1.0 - gone).moved(place.way_out * gone);
        draw_corners(brush, [told_disc, &version]);
        if let Some(told) = told {
            let size = Vec2::new(sizes.width, refusal);
            draw_refusal(brush, Rect::from_min_size(place.column.left_top(), size), told);
        }
        let column = place.column.with_min_y(place.column.top() + over);
        let mut buttons = Vec::new();
        let mut top = column.top();
        for (place, button) in own.into_iter().enumerate() {
            let words = words(place);
            let size = Vec2::new(column.width(), words.height);
            let area = Rect::from_min_size(Pos2::new(column.left(), top), size);
            top += words.height + sizes.gap;
            buttons.push((button, area, &words.word));
        }
        if let Some(news) = news {
            let update = &brush.look.sizes.update;
            let place = column.left_bottom() + Vec2::new(0.0, update.gap);
            let area = Rect::from_min_size(place, Vec2::new(column.width(), update.height));
            let area = draw_update(brush, area, news, texts);
            if let Some(button) = HomeButton::of_update(news) {
                buttons.push((button, area, &update.button.word));
            }
        }
        let names: Vec<_> = buttons.iter().map(|(button, ..)| *button).collect();
        let mut used = self.follow(input, &names);
        let mut turned = input.right;
        for (button, area, _) in &buttons {
            let zone = brush.zone(*area, button);
            if zone.clicked() || zone.hovered() && input.is_pointed {
                self.chosen = Some(*button);
            }
            if zone.clicked() {
                used = Some(*button);
                // The left half makes the game quieter, and the right one louder.
                let clicked = zone.interact_pointer_pos().unwrap_or(area.center());
                turned = if clicked.x < area.center().x { -1 } else { 1 };
            }
        }
        for (button, area, lettering) in buttons {
            let has_failed = news.is_some_and(|news| news.has_failed);
            let mut text = button.text(texts, disc, has_failed);
            if button == HomeButton::Volume {
                text = format!("{text} {volume} %");
            }
            let state = ButtonState {
                is_chosen: self.chosen == Some(button),
                is_usable: button.is_usable(disc),
            };
            draw_button(brush, area, &text, lettering, state);
            if button == HomeButton::Volume {
                draw_turns(brush, area, lettering);
            }
        }
        let used = used.filter(|button| button.is_usable(disc));
        // What a disc changes comes first.
        if used == Some(HomeButton::Disc) {
            self.chosen = None;
        }
        if self.chosen == Some(HomeButton::Volume) && turned != 0 {
            return Some(HomeAct::TurnVolume(turned.signum() as i8));
        }
        used.map(HomeAct::Use)
    }

    /// Follows the keys, and gives the button that they use.
    fn follow(&mut self, input: LauncherInput, buttons: &[HomeButton]) -> Option<HomeButton> {
        let known = buttons.iter().position(|button| self.chosen == Some(*button));
        let place = known.unwrap_or_default() as i32 + input.down;
        let place = place.rem_euclid(buttons.len().max(1) as i32) as usize;
        self.chosen = buttons.get(place).copied();
        self.chosen.filter(|_| input.is_confirmed)
    }
}

/// Draws what makes the game quieter and louder, at both ends of the button of the volume.
fn draw_turns(brush: Brush, area: Rect, lettering: &Lettering) {
    let inside = area.height() / 2.0;
    for (text, across) in [("-", area.left() + inside), ("+", area.right() - inside)] {
        brush.write(Words {
            text,
            place: Pos2::new(across, area.center().y),
            side: Side::Around,
            lettering,
            colour: brush.look.window.colours.light,
            most: area.height(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_go_from_button_to_button() {
        use HomeButton::{Disc, Download, Mods, Play, Quit};
        let mut page = HomePage::default();
        let down = |down| LauncherInput {
            down,
            ..LauncherInput::default()
        };
        let buttons = [Play, Disc, Mods, Quit];
        assert_eq!(page.follow(down(0), &buttons), None);
        assert_eq!(page.chosen, Some(Play));
        page.follow(down(-1), &buttons);
        assert_eq!(page.chosen, Some(Quit));
        // The next version comes under what the player has chosen, which stays the same.
        page.follow(down(0), &[Play, Disc, Mods, Quit, Download]);
        assert_eq!(page.chosen, Some(Quit));
        let confirmed = LauncherInput {
            down: 1,
            is_confirmed: true,
            ..LauncherInput::default()
        };
        assert_eq!(
            page.follow(confirmed, &[Play, Disc, Mods, Quit, Download]),
            Some(Download)
        );
        // What is no longer there is not chosen any more.
        page.follow(down(0), &buttons);
        assert_eq!(page.chosen, Some(Play));
    }
}
