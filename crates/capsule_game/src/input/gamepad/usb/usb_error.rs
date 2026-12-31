use nusb::ErrorKind;
use nusb::transfer::{Direction, TransferError};
use thiserror::Error;

/// A USB device cannot be used.
#[derive(Debug, Error)]
pub enum UsbError {
    /// The system does not tell which devices are there.
    #[error("the USB devices cannot be listed")]
    List(#[source] nusb::Error),
    /// The device is there but cannot be opened.
    #[error("the USB device cannot be opened")]
    Open(#[source] nusb::Error),
    /// Another program uses the interface, or the device has none like this one.
    #[error("the interface {interface} of the USB device cannot be used")]
    Claim {
        /// Its number.
        interface: u8,
        /// Why.
        #[source]
        source: nusb::Error,
    },
    /// The device is not the one that was expected.
    #[error("the USB device has no endpoint for {direction:?}")]
    NoEndpoint {
        /// Where its data would go.
        direction: Direction,
    },
    /// The device does not answer any more.
    #[error("the USB device does not answer")]
    Transfer(#[source] TransferError),
}

impl UsbError {
    /// Whether the system has no driver that lets programs use the device.
    pub fn lacks_driver(&self) -> bool {
        let (Self::Open(source) | Self::Claim { source, .. }) = self else {
            return false;
        };
        source.kind() == ErrorKind::Unsupported
    }
}
