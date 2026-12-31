use serde::Deserialize;

use super::BorgKind;
use super::unit_sounds::ScriptCall;

/// What the scripts of some borgs ask for when the clip they play starts moving the unit, or stops.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovementCall {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// Number of what their scripts ask their program for.
    pub call: u8,
    /// Whether the clip moves the unit from then on.
    pub moves_unit: bool,
    /// Whether the unit loses then what speed it had.
    #[serde(default)]
    pub stops: bool,
}

impl MovementCall {
    /// Whether something the script of a borg asks for is this.
    pub(super) fn answers(&self, borg: BorgKind, call: ScriptCall) -> bool {
        self.call == call.number && self.borgs.contains(&borg)
    }

    /// The last of the calls of a step of a borg that is about its movement, if there is one.
    pub(super) fn last<'a>(known: &'a [Self], borg: BorgKind, calls: &[ScriptCall]) -> Option<&'a Self> {
        let mut said = calls.iter().filter_map(|call| {
            let mut known = known.iter();
            known.find(|entry| entry.answers(borg, *call))
        });
        said.next_back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_call_of_a_step_says_whether_the_clip_moves_the_unit() {
        let (first, second) = (
            BorgKind {
                family: 3,
                variant: 0,
            },
            BorgKind {
                family: 0,
                variant: 7,
            },
        );
        let known = [
            MovementCall {
                borgs: vec![first],
                call: 1,
                moves_unit: true,
                stops: true,
            },
            MovementCall {
                borgs: vec![first, second],
                call: 2,
                moves_unit: false,
                stops: false,
            },
        ];
        let calls = [1, 2, 3].map(|number| ScriptCall { number, value: 0 });
        assert_eq!(MovementCall::last(&known, first, &calls), Some(&known[1]));
        assert_eq!(MovementCall::last(&known, first, &calls[..1]), Some(&known[0]));
        assert_eq!(MovementCall::last(&known, second, &calls[..1]), None);
    }
}
