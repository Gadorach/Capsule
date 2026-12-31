use nusb::transfer::{EndpointDirection, EndpointType};
use nusb::{DeviceInfo, Endpoint, Interface, MaybeFuture as _};

use super::UsbError;
use crate::input::bindings::DeviceModel;

/// The devices that are there among the given ones.
///
/// # Errors
/// Fails when the system does not tell which devices are there.
pub fn find(models: &[DeviceModel]) -> Result<Vec<DeviceInfo>, UsbError> {
    let devices = nusb::list_devices().wait().map_err(UsbError::List)?;
    let is_wanted = |device: &DeviceInfo| {
        let (maker, model) = (Some(device.vendor_id()), Some(device.product_id()));
        models
            .iter()
            .any(|wanted| wanted.likeness(maker, model).is_some())
    };
    Ok(devices.filter(is_wanted).collect())
}

/// Takes an interface of a device.
///
/// # Errors
/// Fails when the device has no suitable driver, or when another program has it.
pub fn claim(device: &DeviceInfo, interface: u8) -> Result<Interface, UsbError> {
    let device = device.open().wait().map_err(UsbError::Open)?;
    device
        .detach_and_claim_interface(interface)
        .wait()
        .map_err(|source| UsbError::Claim { interface, source })
}

/// Opens the first endpoint of a kind.
///
/// # Errors
/// Fails when the interface has none.
pub fn open_endpoint<Kind: EndpointType, Way: EndpointDirection>(
    interface: &Interface,
) -> Result<Endpoint<Kind, Way>, UsbError> {
    let descriptor = interface.descriptor();
    let mut endpoints = descriptor.iter().flat_map(|descriptor| descriptor.endpoints());
    let endpoint = endpoints
        .find(|endpoint| endpoint.transfer_type() == Kind::TYPE && endpoint.direction() == Way::DIR)
        .ok_or(UsbError::NoEndpoint { direction: Way::DIR })?;
    interface.endpoint(endpoint.address()).map_err(UsbError::Open)
}
