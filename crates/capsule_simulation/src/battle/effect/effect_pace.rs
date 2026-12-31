/// How an effect goes on in a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::battle) struct EffectPace {
    /// How many ticks pass for it, one being the usual pace.
    pub(in crate::battle) ticks: f32,
    /// How much its unit turns what whirls around it, in degrees, or nothing when that goes at its own pace.
    pub(in crate::battle) whirl_turn: Option<f32>,
}

impl EffectPace {
    /// The pace of an effect whose unit turns nothing around it.
    pub(in crate::battle) const fn of(ticks: f32) -> Self {
        Self {
            ticks,
            whirl_turn: None,
        }
    }
}
