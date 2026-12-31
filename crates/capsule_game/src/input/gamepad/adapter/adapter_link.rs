use std::time::Duration;

use nusb::transfer::{ControlOut, ControlType, In, Interrupt, Out, Recipient};
use nusb::{DeviceInfo, Endpoint, MaybeFuture as _};
use tracing::debug;

use super::super::usb::{UsbError, claim, open_endpoint};
use super::{AdapterPort, AdapterReport, SLOT_COUNT};

/// The only interface of an adapter.
const INTERFACE: u8 = 0;
/// Message after which the adapter tells what its controllers do.
const START: u8 = 0x13;
/// First byte of the message that turns the motors on and off.
const MOTORS: u8 = 0x11;
/// Request of the USB devices for people that chooses how they tell what happens.
const SET_PROTOCOL: u8 = 0x0b;
/// Choice of the device's own reports.
const REPORT_PROTOCOL: u16 = 1;
/// Reports the system waits for at the same time, so that none is lost between two of them.
const EXPECTED_REPORTS: usize = 2;
/// Time the adapter has to take a message.
const PATIENCE: Duration = Duration::from_millis(500);
/// Time after which the adapter is silent, long enough for a dozen reports.
const SILENCE: Duration = Duration::from_millis(100);

/// An adapter the system lets this program use.
#[derive(Debug)]
pub struct AdapterLink {
    reports: Endpoint<Interrupt, In>,
    orders: Endpoint<Interrupt, Out>,
}

impl AdapterLink {
    /// Opens an adapter and asks it for what its controllers do.
    ///
    /// # Errors
    /// Fails when the adapter has no suitable driver, when another program has it, or when it does not answer.
    pub fn open(device: &DeviceInfo) -> Result<Self, UsbError> {
        let interface = claim(device, INTERFACE)?;
        let protocol = ControlOut {
            control_type: ControlType::Class,
            recipient: Recipient::Interface,
            request: SET_PROTOCOL,
            value: REPORT_PROTOCOL,
            index: u16::from(INTERFACE),
            data: &[],
        };
        // Some makers need it, and the adapters of the others refuse it.
        if let Err(error) = interface.control_out(protocol, PATIENCE).wait() {
            debug!(%error, "the adapter keeps its own protocol");
        }
        let mut link = Self {
            reports: open_endpoint(&interface)?,
            orders: open_endpoint(&interface)?,
        };
        link.tell(vec![START])?;
        while link.reports.pending() < EXPECTED_REPORTS {
            let room = link.reports.allocate(link.reports.max_packet_size());
            link.reports.submit(room);
        }
        Ok(link)
    }

    fn tell(&mut self, message: Vec<u8>) -> Result<(), UsbError> {
        let told = self.orders.transfer_blocking(message.into(), PATIENCE);
        told.into_result().map(drop).map_err(UsbError::Transfer)
    }
}

impl AdapterPort for AdapterLink {
    fn read(&mut self) -> Result<Option<AdapterReport>, UsbError> {
        let Some(received) = self.reports.wait_next_complete(SILENCE) else {
            return Ok(None);
        };
        let bytes = received.into_result().map_err(UsbError::Transfer)?;
        let report = AdapterReport::read(&bytes);
        self.reports.submit(bytes);
        Ok(report)
    }

    fn shake(&mut self, shaken: [bool; SLOT_COUNT]) -> Result<(), UsbError> {
        let motors = shaken.map(u8::from);
        self.tell([MOTORS].into_iter().chain(motors).collect())
    }
}
