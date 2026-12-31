use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use std::{io, thread};

use nusb::DeviceId;
use nusb::transfer::{Bulk, Out};
use tracing::{info, warn};

use super::{UsbError, claim, find, open_endpoint};
use crate::input::bindings::WakeUp;

/// Name of the thread that looks for the gamepads.
const THREAD: &str = "gamepad wake-up";
/// Time between two looks at the devices.
const PACE: Duration = Duration::from_secs(1);
/// Time a gamepad has to take a message.
const PATIENCE: Duration = Duration::from_secs(1);

/// Wakes the gamepads that say nothing on their own, as long as it is kept.
#[derive(Debug)]
pub struct WakeCaller {
    /// What the thread ends with.
    _presence: Sender<Infallible>,
}

impl WakeCaller {
    /// Starts to look for the gamepads.
    ///
    /// # Errors
    /// Fails when the system refuses another thread.
    pub fn start(wake_ups: Vec<WakeUp>) -> io::Result<Self> {
        let (presence, end) = mpsc::channel();
        let work = move || watch(&wake_ups, &end);
        thread::Builder::new().name(THREAD.to_owned()).spawn(work)?;
        Ok(Self { _presence: presence })
    }
}

/// Goes on until nobody needs it any more.
fn watch(wake_ups: &[WakeUp], end: &Receiver<Infallible>) {
    // Whether each device that is there has been woken.
    let mut known = HashMap::new();
    let mut is_blind = false;
    loop {
        match look(wake_ups, &known) {
            Ok(seen) => known = seen,
            Err(error) if !is_blind => {
                warn!(
                    error = &error as &dyn std::error::Error,
                    "no gamepad can be woken"
                );
                is_blind = true;
            }
            Err(_) => {}
        }
        if end.recv_timeout(PACE) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

/// Wakes the gamepads that have not been woken yet, and tells which ones are there.
///
/// One that refuses is tried again each time, as Windows is not always ready when it says that a device is there.
fn look(wake_ups: &[WakeUp], known: &HashMap<DeviceId, bool>) -> Result<HashMap<DeviceId, bool>, UsbError> {
    let mut seen = HashMap::new();
    for wake_up in wake_ups {
        for device in find(&wake_up.devices)? {
            let before = known.get(&device.id()).copied();
            let is_awake = before == Some(true)
                || match wake(&device, wake_up) {
                    Ok(()) => {
                        info!(name = device.product_string(), "gamepad woken");
                        true
                    }
                    Err(error) => {
                        if before.is_none() {
                            let error = &error as &dyn std::error::Error;
                            warn!(
                                name = device.product_string(),
                                error, "the gamepad cannot be woken"
                            );
                        }
                        false
                    }
                };
            seen.insert(device.id(), is_awake);
        }
    }
    Ok(seen)
}

fn wake(device: &nusb::DeviceInfo, wake_up: &WakeUp) -> Result<(), UsbError> {
    let interface = claim(device, wake_up.interface)?;
    let mut ear = open_endpoint::<Bulk, Out>(&interface)?;
    for message in &wake_up.messages {
        let told = ear.transfer_blocking(message.clone().into(), PATIENCE);
        told.into_result().map_err(UsbError::Transfer)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gamepad_that_is_not_there_is_not_woken() {
        let wake_up = WakeUp {
            devices: vec!["ffff:fffe".parse().expect("a device")],
            interface: 1,
            messages: vec![vec![0]],
        };
        let seen = look(&[wake_up], &HashMap::new()).expect("the devices");
        assert!(seen.is_empty());
    }

    #[test]
    fn the_thread_ends_with_its_caller() {
        let (presence, end) = mpsc::channel();
        let thread = thread::spawn(move || watch(&[], &end));
        drop(presence);
        thread.join().expect("a thread that ends");
    }
}
