use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use serde::Deserialize;
use toml::Value;

/// What a field is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// A byte from -128 to 127.
    I8,
    /// A byte from 0 to 255.
    U8,
    /// Two bytes, with a sign.
    I16,
    /// Two bytes, without any sign.
    U16,
    /// Four bytes, with a sign.
    I32,
    /// A decimal number.
    F32,
    /// The address of a list of moments, each being a tick followed by decimal numbers.
    Track,
    /// The address of a list of places, each being a decimal time followed by decimal numbers, that ends at a time
    /// under zero.
    Path,
}

/// Bytes of the number that opens a moment, then of its tick.
const MOMENT_MARK_SIZE: u32 = 2;
const MOMENT_TICK_SIZE: u32 = 2;
/// Most moments or places a list can have.
const LONGEST_LIST: u32 = 64;

impl FieldKind {
    /// Number of bytes it takes.
    pub(in crate::import) const fn size(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::F32 | Self::Track | Self::Path => 4,
        }
    }

    /// Reads the field at an address.
    pub(in crate::import) fn read(
        self,
        executable: &DolExecutable,
        address: Address,
    ) -> Result<Value, DolExecutableError> {
        let number = match self {
            Self::I8 => executable.i8(address)?.into(),
            Self::U8 => executable.u8(address)?.into(),
            Self::I16 => executable.i16(address)?.into(),
            Self::U16 => executable.u16(address)?.into(),
            Self::I32 => executable.u32(address)?.cast_signed().into(),
            Self::F32 => return Ok(Value::Float(executable.f32(address)?.into())),
            Self::Track => return read_track(executable, address, 1),
            Self::Path => return read_path(executable, address, 1),
        };
        Ok(Value::Integer(number))
    }

    /// Reads a list of `count` fields that starts at an address, or the field alone without any count.
    pub(in crate::import) fn read_all(
        self,
        executable: &DolExecutable,
        address: Address,
        count: Option<u32>,
    ) -> Result<Value, DolExecutableError> {
        match self {
            Self::Track => return read_track(executable, address, count.unwrap_or(1)),
            Self::Path => return read_path(executable, address, count.unwrap_or(1)),
            _ => {}
        }
        let read = |index| self.read(executable, address.offset(index * self.size()));
        match count {
            Some(count) => Ok(Value::Array((0..count).map(read).collect::<Result<_, _>>()?)),
            None => read(0),
        }
    }
}

/// Reads the list of moments whose address is at another address, each with `count` numbers after its tick.
///
/// A record without any list gives an empty one.
fn read_track(executable: &DolExecutable, address: Address, count: u32) -> Result<Value, DolExecutableError> {
    let Some(start) = executable.pointer(address)? else {
        return Ok(Value::Array(Vec::new()));
    };
    let opening = MOMENT_MARK_SIZE + MOMENT_TICK_SIZE;
    let size = opening + count * FieldKind::F32.size();
    let mut moments = Vec::new();
    for index in 0..LONGEST_LIST {
        let moment = start.offset(index * size);
        if executable.i16(moment)? < 0 {
            break;
        }
        let tick = executable.i16(moment.offset(MOMENT_MARK_SIZE))?;
        moments.push(numbers_after(
            executable,
            tick.into(),
            moment.offset(opening),
            count,
        )?);
    }
    Ok(Value::Array(moments))
}

/// Reads the list of places whose address is at another address, each with `count` numbers after its time.
fn read_path(executable: &DolExecutable, address: Address, count: u32) -> Result<Value, DolExecutableError> {
    let start = Address(executable.u32(address)?);
    let size = (1 + count) * FieldKind::F32.size();
    let mut places = Vec::new();
    for index in 0..LONGEST_LIST {
        let place = start.offset(index * size);
        let time = executable.f32(place)?;
        if time < 0.0 {
            break;
        }
        places.push(numbers_after(
            executable,
            time.into(),
            place.offset(FieldKind::F32.size()),
            count,
        )?);
    }
    Ok(Value::Array(places))
}

/// A time, then the `count` decimal numbers that start at an address.
fn numbers_after(
    executable: &DolExecutable,
    time: f64,
    address: Address,
    count: u32,
) -> Result<Value, DolExecutableError> {
    let mut numbers = vec![Value::Float(time)];
    for index in 0..count {
        let number = address.offset(index * FieldKind::F32.size());
        numbers.push(FieldKind::F32.read(executable, number)?);
    }
    Ok(Value::Array(numbers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_ends_at_a_time_under_zero() {
        const FIELD: Address = Address(0x8000_1000);
        let mut data = 0x8000_1004_u32.to_be_bytes().to_vec();
        for number in [2.5_f32, 10.0, 20.0, 2.75, 30.0, 40.0, -1.0, 0.0, 0.0] {
            data.extend(number.to_be_bytes());
        }
        let executable = DolExecutable::new([(FIELD, data)]);
        let path = FieldKind::Path
            .read_all(&executable, FIELD, Some(2))
            .expect("mapped");
        let place = |numbers: [f64; 3]| Value::Array(numbers.map(Value::Float).to_vec());
        assert_eq!(
            path,
            Value::Array(vec![place([2.5, 10.0, 20.0]), place([2.75, 30.0, 40.0])])
        );
    }
}
