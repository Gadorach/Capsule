use super::super::usb::UsbError;
use super::{AdapterReport, SLOT_COUNT};

/// An adapter that has been opened.
pub trait AdapterPort {
    /// Waits for what the controllers do, or gives nothing when the adapter has been silent for a while.
    ///
    /// # Errors
    /// Fails when the adapter does not answer any more.
    fn read(&mut self) -> Result<Option<AdapterReport>, UsbError>;

    /// Turns the motor of each controller on or off.
    ///
    /// # Errors
    /// Fails when the adapter does not answer any more.
    fn shake(&mut self, shaken: [bool; SLOT_COUNT]) -> Result<(), UsbError>;
}
