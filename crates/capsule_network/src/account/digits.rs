//! Bytes written with digits, for people to read and copy them.

/// Digits that write a byte.
const BYTE_DIGITS: usize = 2;
/// Base of the digits.
const BASE: u32 = 16;

/// Writes some bytes with digits.
#[must_use]
pub fn written(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes that a text writes, unless it writes another number of them or anything else.
#[must_use]
pub fn read<const COUNT: usize>(text: &str) -> Option<[u8; COUNT]> {
    if text.len() != COUNT * BYTE_DIGITS || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; COUNT];
    for (byte, digits) in bytes.iter_mut().zip(text.as_bytes().chunks(BYTE_DIGITS)) {
        let digits = digits.iter().map(|digit| char::from(*digit).to_digit(BASE));
        let number = digits.reduce(|high, low| Some(high? * BASE + low?)).flatten();
        *byte = u8::try_from(number?).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_read_as_they_are_written() {
        let bytes = [0, 9, 0xab, 0xff];
        assert_eq!(written(&bytes), "0009abff");
        assert_eq!(read(&written(&bytes)), Some(bytes));
        assert_eq!(read::<4>("0009abf"), None);
        assert_eq!(read::<4>("0009abfg"), None);
        assert_eq!(read::<2>("é9ab"), None);
    }
}
