use serde::Deserialize;

use super::unit_sounds::ScriptCall;

/// What the scripts of a borg ask its program for, when it launches or shows something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskedCall {
    /// Number of what they ask for.
    pub call: u8,
    /// Number that goes with it, or nothing when any does.
    #[serde(default)]
    pub value: Option<u8>,
}

impl AskedCall {
    /// Whether something the scripts ask for is this one.
    pub(super) fn answers(self, call: ScriptCall) -> bool {
        call.number == self.call && self.value.is_none_or(|value| value == call.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_without_value_answers_all_those_of_its_number() {
        let launch = |value| AskedCall { call: 4, value };
        let calls = [(4, 0), (4, 1), (3, 0)].map(|(number, value)| ScriptCall { number, value });
        assert_eq!(calls.map(|call| launch(None).answers(call)), [true, true, false]);
        assert_eq!(
            calls.map(|call| launch(Some(1)).answers(call)),
            [false, true, false]
        );
    }
}
