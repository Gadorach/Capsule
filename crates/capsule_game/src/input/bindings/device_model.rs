use std::str::FromStr;

use serde::Deserialize;
use thiserror::Error;

const SEPARATOR: char = ':';
const HEXADECIMAL: u32 = 16;

/// The devices of a maker, or one of its models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct DeviceModel {
    maker: u16,
    model: Option<u16>,
}

/// The text does not name a device.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not a maker or a maker and a model, such as `054c` or `054c:09cc`")]
pub struct InvalidDeviceModel {
    /// The rejected text.
    pub text: String,
}

impl DeviceModel {
    /// How well it describes a device: nothing when it is another one, more for the exact model than for its maker.
    pub fn likeness(&self, maker: Option<u16>, model: Option<u16>) -> Option<u8> {
        if maker != Some(self.maker) {
            return None;
        }
        match self.model {
            None => Some(0),
            own => (own == model).then_some(1),
        }
    }
}

impl FromStr for DeviceModel {
    type Err = InvalidDeviceModel;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |text: &str| u16::from_str_radix(text, HEXADECIMAL).ok();
        let read = || match text.split_once(SEPARATOR) {
            None => Some(Self {
                maker: number(text)?,
                model: None,
            }),
            Some((maker, model)) => Some(Self {
                maker: number(maker)?,
                model: Some(number(model)?),
            }),
        };
        read().ok_or_else(|| InvalidDeviceModel {
            text: text.to_owned(),
        })
    }
}

impl TryFrom<String> for DeviceModel {
    type Error = InvalidDeviceModel;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_more_exact_than_its_maker() {
        let maker: DeviceModel = "054c".parse().expect("a maker");
        let model: DeviceModel = "054c:09cc".parse().expect("a model");
        assert_eq!(maker.likeness(Some(0x054c), Some(0x09cc)), Some(0));
        assert_eq!(model.likeness(Some(0x054c), Some(0x09cc)), Some(1));
        assert_eq!(model.likeness(Some(0x054c), Some(0x0ce6)), None);
        assert_eq!(maker.likeness(None, None), None);
        assert!("sony".parse::<DeviceModel>().is_err());
    }
}
