use serde::Serialize;

/// What a place in a battle has done since the battle has begun, its borgs following each other.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct UnitTally {
    /// Attacks it has given.
    pub attacks: u32,
    /// Enemies its attacks have reached, once for each attack.
    pub hits: u32,
    /// Attacks of the enemies that were aimed at it.
    pub threats: u32,
    /// Those that have reached it.
    pub struck: u32,
    /// Attacks that have reached it without being aimed at it, or given by its team.
    pub struck_by_chance: u32,
    /// Hit points it has taken from the enemies.
    pub damage_given: f32,
    /// Hit points it has lost.
    pub damage_taken: f32,
    /// Enemies it has defeated.
    pub defeats: u32,
    /// Energy the borgs it has defeated were worth.
    pub energy_destroyed: f32,
    /// Borgs it has lost.
    pub losses: u32,
    /// Energy they were worth.
    pub energy_lost: f32,
    /// Allies its attacks have reached, once for each attack.
    pub ally_hits: u32,
    /// Hit points it has taken from its allies.
    pub ally_damage: f32,
    /// Borgs its allies have lost.
    pub ally_losses: u32,
    /// Energy they were worth.
    pub ally_energy_lost: f32,
    /// Whether it has given the first hit of the battle.
    pub has_struck_first: bool,
}

impl UnitTally {
    /// What is counted before the battle.
    pub(in crate::battle) const NOTHING: Self = Self {
        attacks: 0,
        hits: 0,
        threats: 0,
        struck: 0,
        struck_by_chance: 0,
        damage_given: 0.0,
        damage_taken: 0.0,
        defeats: 0,
        energy_destroyed: 0.0,
        losses: 0,
        energy_lost: 0.0,
        ally_hits: 0,
        ally_damage: 0.0,
        ally_losses: 0,
        ally_energy_lost: 0.0,
        has_struck_first: false,
    };
}
