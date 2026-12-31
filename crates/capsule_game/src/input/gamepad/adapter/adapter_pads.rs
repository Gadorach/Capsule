use gilrs::Axis;
use tracing::warn;

use super::{
    AdapterNews, AdapterReport, AdapterTrouble, AdapterWatch, ControllerReport, SLOT_COUNT, Trigger,
};
use crate::input::bindings::AdapterBindings;
use crate::input::gamepad::PadEvent;

/// The controllers of the original that are on an adapter.
#[derive(Debug)]
pub struct AdapterPads {
    bindings: AdapterBindings,
    /// What reads the adapter, unless the system has refused it.
    watch: Option<AdapterWatch>,
    trouble: Option<AdapterTrouble>,
    controllers: [Option<Controller>; SLOT_COUNT],
    /// Whether what the controllers do is for this game.
    is_heard: bool,
    /// Whether the controllers can vibrate, their motors having a single strength.
    vibrates: bool,
    shaken: [bool; SLOT_COUNT],
}

/// A controller of the original.
#[derive(Debug, Clone, Copy)]
struct Controller {
    /// Where its sticks were when it has been plugged, and the least its triggers have given.
    rest: ControllerReport,
    last: ControllerReport,
    /// Where each button was the last time it has been told, from 0 to 1.
    told: [f32; ControllerReport::BUTTONS.len()],
}

impl AdapterPads {
    /// Starts to look for an adapter, and knows the controllers of the one that is already there.
    pub fn new(bindings: AdapterBindings, vibrates: bool) -> Self {
        let watch = AdapterWatch::start(bindings.devices.clone());
        let watch = watch.inspect_err(|error| warn!(%error, "no adapter can be read"));
        let mut pads = Self::without_adapter(bindings);
        pads.watch = watch.ok();
        pads.vibrates = vibrates;
        if let Some(news) = pads.watch.as_ref().and_then(AdapterWatch::first_news) {
            pads.learn(news);
        }
        pads
    }

    fn without_adapter(bindings: AdapterBindings) -> Self {
        Self {
            bindings,
            watch: None,
            trouble: None,
            controllers: [None; SLOT_COUNT],
            is_heard: true,
            vibrates: true,
            shaken: [false; SLOT_COUNT],
        }
    }

    /// The places that have a controller.
    pub fn places(&self) -> impl Iterator<Item = usize> {
        let places = self.controllers.iter().enumerate();
        places.filter_map(|(place, controller)| controller.is_some().then_some(place))
    }

    /// Why an adapter that is there cannot be used.
    pub const fn trouble(&self) -> Option<AdapterTrouble> {
        self.trouble
    }

    /// Tells whether what the controllers do is for this game, the adapter being read whatever window is in use.
    pub const fn hear(&mut self, is_heard: bool) {
        self.is_heard = is_heard;
    }

    /// What has happened to the controller of each place since the last call.
    pub fn events(&mut self) -> Vec<(usize, PadEvent)> {
        let news: Vec<_> = self.watch.iter().flat_map(AdapterWatch::news).collect();
        news.into_iter().flat_map(|news| self.learn(news)).collect()
    }

    fn learn(&mut self, news: AdapterNews) -> Vec<(usize, PadEvent)> {
        let report = match news {
            AdapterNews::Report(report) => {
                self.trouble = None;
                report
            }
            AdapterNews::Away(trouble) => {
                self.trouble = trouble;
                AdapterReport::default()
            }
        };
        let mut events = Vec::new();
        for (place, report) in report.controllers.into_iter().enumerate() {
            let known = &mut self.controllers[place];
            match (known.as_mut(), report) {
                (None, None) => {}
                (Some(_), None) => {
                    *known = None;
                    events.push((place, PadEvent::Disconnected));
                }
                (None, Some(report)) => {
                    *known = Some(Controller::new(report));
                    events.push((place, PadEvent::Connected));
                }
                (Some(controller), Some(report)) => {
                    let moves = controller.follow(report, self.is_heard, &self.bindings);
                    events.extend(moves.into_iter().map(|event| (place, event)));
                }
            }
        }
        events
    }

    /// Where an axis of a controller is, from -1 to 1.
    pub fn value(&self, place: usize, axis: Axis) -> f32 {
        let controller = self.controllers.get(place).and_then(Option::as_ref);
        let controller = controller.filter(|_| self.is_heard);
        controller.map_or(0.0, |controller| controller.value(axis, &self.bindings))
    }

    /// Makes the controllers of the given places vibrate, and stops the others.
    pub fn shake(&mut self, shaken: [bool; SLOT_COUNT]) {
        let shaken = shaken.map(|is_shaken| is_shaken && self.vibrates);
        if shaken != self.shaken
            && let Some(watch) = &self.watch
        {
            watch.shake(shaken);
            self.shaken = shaken;
        }
    }
}

impl Controller {
    /// A controller that has just been plugged, nobody touching it.
    fn new(report: ControllerReport) -> Self {
        Self {
            rest: report,
            last: report,
            told: Default::default(),
        }
    }

    /// Follows the controller and gives the buttons that have moved, all of them being free when it is not heard.
    fn follow(
        &mut self,
        report: ControllerReport,
        is_heard: bool,
        bindings: &AdapterBindings,
    ) -> Vec<PadEvent> {
        for (rest, now) in self.rest.triggers.iter_mut().zip(report.triggers) {
            *rest = now.min(*rest);
        }
        self.last = report;
        let mut events = Vec::new();
        let buttons = ControllerReport::BUTTONS.into_iter().zip(report.pressed());
        for ((button, is_down), told) in buttons.zip(&mut self.told) {
            let travel = Trigger::of(button).map_or(0.0, |trigger| {
                let place = trigger as usize;
                let travel = report.triggers[place] - self.rest.triggers[place];
                f32::from(travel) / bindings.trigger_reach
            });
            let position = if is_down { 1.0 } else { travel.min(1.0) };
            let position = if is_heard { position } else { 0.0 };
            if position != *told {
                *told = position;
                events.push(PadEvent::Moved {
                    button,
                    position,
                    code: None,
                });
            }
        }
        events
    }

    fn value(&self, axis: Axis, bindings: &AdapterBindings) -> f32 {
        let of = |stick: fn(&ControllerReport) -> [u8; 2], axis: usize| {
            let tilt = f32::from(stick(&self.last)[axis]) - f32::from(stick(&self.rest)[axis]);
            (tilt / bindings.stick_reach).clamp(-1.0, 1.0)
        };
        match axis {
            Axis::LeftStickX => of(|report| report.movement, 0),
            Axis::LeftStickY => of(|report| report.movement, 1),
            Axis::RightStickX => of(|report| report.view, 0),
            Axis::RightStickY => of(|report| report.view, 1),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use gilrs::Button;

    use super::*;

    const START: [u8; 9] = [0x10, 0, 0, 0x7c, 0x84, 0x80, 0x80, 0x1e, 0x28];

    fn pads() -> AdapterPads {
        AdapterPads::without_adapter(AdapterBindings {
            devices: Vec::new(),
            stick_reach: 100.0,
            trigger_reach: 150.0,
        })
    }

    /// What the adapter tells when only its second place has a controller.
    fn report(second: [u8; 9]) -> AdapterNews {
        let bytes: Vec<_> = [0x21]
            .into_iter()
            .chain([0; 9])
            .chain(second)
            .chain([0; 18])
            .collect();
        AdapterNews::Report(AdapterReport::read(&bytes).expect("a report"))
    }

    fn moved(button: Button, position: f32) -> (usize, PadEvent) {
        let code = None;
        (
            1,
            PadEvent::Moved {
                button,
                position,
                code,
            },
        )
    }

    #[test]
    fn a_controller_is_plugged_used_then_unplugged_with_its_adapter() {
        let mut pads = pads();
        assert_eq!(pads.learn(report(START)), [(1, PadEvent::Connected)]);
        assert_eq!(pads.places().collect::<Vec<_>>(), [1]);
        assert_eq!(pads.learn(report(START)), []);

        let mut held = START;
        held[1] = 0x01;
        assert_eq!(pads.learn(report(held)), [moved(Button::South, 1.0)]);
        assert_eq!(pads.learn(report(START)), [moved(Button::South, 0.0)]);

        let trouble = Some(AdapterTrouble::WithoutDriver);
        assert_eq!(
            pads.learn(AdapterNews::Away(trouble)),
            [(1, PadEvent::Disconnected)]
        );
        assert_eq!((pads.places().count(), pads.trouble()), (0, trouble));
        assert_eq!(pads.learn(report(START)), [(1, PadEvent::Connected)]);
        assert_eq!(pads.trouble(), None);
    }

    #[test]
    fn the_sticks_are_measured_from_where_they_rest() {
        let mut pads = pads();
        pads.learn(report(START));
        assert_eq!(pads.value(1, Axis::LeftStickX), 0.0);
        let mut tilted = START;
        tilted[3..7].copy_from_slice(&[0x7c + 50, 0x84 - 100, 0xff, 0x80]);
        pads.learn(report(tilted));
        let axes = [
            Axis::LeftStickX,
            Axis::LeftStickY,
            Axis::RightStickX,
            Axis::RightStickY,
        ];
        assert_eq!(axes.map(|axis| pads.value(1, axis)), [0.5, -1.0, 1.0, 0.0]);
        assert_eq!(pads.value(0, Axis::LeftStickX), 0.0, "nothing is plugged there");
    }

    #[test]
    fn a_trigger_goes_down_slowly_then_clicks() {
        let mut pads = pads();
        let mut held = START;
        held[8] = 0x28 + 75;
        pads.learn(report(START));
        assert_eq!(pads.learn(report(held)), [moved(Button::RightTrigger2, 0.5)]);
        held[2] = 0x04;
        assert_eq!(pads.learn(report(held)), [moved(Button::RightTrigger2, 1.0)]);

        // One that was held when the controller was plugged rests where it goes back to.
        let mut pads = self::pads();
        pads.learn(report(held));
        assert_eq!(pads.learn(report(START)), []);
        held[2] = 0;
        assert_eq!(pads.learn(report(held)), [moved(Button::RightTrigger2, 0.5)]);
    }

    #[test]
    fn a_controller_does_nothing_in_another_window() {
        let mut pads = pads();
        let mut held = START;
        held[1] = 0x01;
        held[3] = 0xff;
        pads.learn(report(START));
        pads.learn(report(held));
        pads.hear(false);
        assert_eq!(pads.learn(report(held)), [moved(Button::South, 0.0)]);
        assert_eq!(pads.value(1, Axis::LeftStickX), 0.0);
        pads.hear(true);
        assert_eq!(pads.learn(report(held)), [moved(Button::South, 1.0)]);
        assert_eq!(pads.value(1, Axis::LeftStickX), 1.0);
    }
}
