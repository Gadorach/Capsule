use serde::Deserialize;

use super::asked_call::AskedCall;
use super::unit_sounds::ScriptCall;

/// What the scripts of a borg ask its program for, when it shows something.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SightBinding {
    /// Number of what they ask for.
    pub call: u8,
    /// Number that goes with it, or nothing when any does.
    #[serde(default)]
    pub value: Option<u8>,
    /// What they ask for once it must not be shown any more, whichever comes first, or nothing when it only lasts its own
    /// time.
    #[serde(default)]
    pub until: Vec<AskedCall>,
}

impl SightBinding {
    /// What they ask for when it starts.
    pub(super) const fn start(&self) -> AskedCall {
        AskedCall {
            call: self.call,
            value: self.value,
        }
    }

    /// Whether something they ask for starts it or stops it.
    pub(super) fn answers(&self, call: ScriptCall) -> bool {
        self.start().answers(call) || self.until.iter().any(|end| end.answers(call))
    }

    /// Whether it is shown once they have asked for these things one after the other, or nothing when none changes it.
    pub(super) fn lasts_after(&self, calls: &[ScriptCall]) -> Option<bool> {
        let mut changes = calls.iter().filter_map(|call| {
            let starts = self.start().answers(*call);
            let stops = self.until.iter().any(|end| end.answers(*call));
            (starts || stops).then_some(starts)
        });
        changes.next_back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sight_lasts_until_the_first_of_its_ends() {
        let sight = SightBinding {
            call: 1,
            value: Some(0),
            until: [1, 2]
                .map(|value| AskedCall {
                    call: 1,
                    value: Some(value),
                })
                .to_vec(),
        };
        let after = |values: &[u8]| {
            let calls = values.iter().map(|&value| ScriptCall { number: 1, value });
            sight.lasts_after(&calls.collect::<Vec<_>>())
        };
        let moments: [&[u8]; 4] = [&[0], &[2], &[0, 2], &[4]];
        assert_eq!(moments.map(after), [Some(true), Some(false), Some(false), None]);
    }
}
