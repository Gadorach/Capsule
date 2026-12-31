use capsule_content::definition::RulesDefinition;

/// What the rules say about the limits of every stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArenaMargins {
    /// Distance units keep from its sides.
    pub units: f32,
    /// Distance shots can go beyond its sides and its top.
    pub shots: f32,
    /// Height under which shots are lost.
    pub lowest_shot: f32,
    /// Height of the direction of a wall from which it is a ceiling too for what is under it.
    pub hanging_wall: f32,
}

impl From<&RulesDefinition> for ArenaMargins {
    fn from(rules: &RulesDefinition) -> Self {
        Self {
            units: rules.wall_margin,
            shots: rules.shot_margin,
            lowest_shot: rules.lowest_shot,
            hanging_wall: rules.hanging_wall,
        }
    }
}
