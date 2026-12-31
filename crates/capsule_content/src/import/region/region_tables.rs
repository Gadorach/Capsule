use capsule_disc::executable::Address;
use serde::Deserialize;

/// Addresses of the tables of the game.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionTables {
    /// Number of borgs in each family.
    pub variant_counts: Address,
    /// Functions that prepare the borgs, by family.
    pub borg_setups: Address,
    /// Energy costs, by family.
    pub energy_costs: Address,
    /// Piece of the scene of the icons for each borg, by family.
    pub icons: Address,
    /// Records by level, by family.
    pub statistics: Address,
    /// First record of each colour.
    pub colour_rows: Address,
    /// Kind of growth of each borg, by family.
    pub growths: Address,
    /// Experience needed to leave each level, by kind of growth.
    pub growth_levels: Address,
    /// Affinity of each borg, by family.
    pub affinities: Address,
    /// How rare each borg is, by family.
    pub rarities: Address,
    /// Damage multipliers between affinities.
    pub affinity_chart: Address,
    /// Damage multipliers after some hits in a row.
    pub combo_resistance: Address,
    /// What the hits of the allies of each commander gather is multiplied by.
    pub commander_gains: Address,
    /// What the swings every borg can start do.
    pub common_strikes: Address,
    /// Where the function that places and resizes the borgs shown alone starts for each family.
    pub shown_borgs: Address,
    /// Middle of the small constants of the game.
    pub small_constants: Address,
    /// Distances from an ally the borgs come back at.
    pub return_distances: Address,
    /// Number of the file of each stage, for each time of the day.
    pub stage_files: Address,
    /// The list of the patterns the controllers vibrate with.
    pub rumble_patterns: Address,
    /// Ways the camera shows for a moment what a unit does.
    pub camera_shots: Address,
    /// Groups the camera draws one of these ways from.
    pub camera_shot_groups: Address,
    /// How the lights of a battle change for a while.
    pub light_fades: Address,
    /// The list of the colours added to the units for a moment.
    pub glows: Address,
    /// Lowest height of each stage.
    pub stage_floors: Address,
    /// Highest height of each stage.
    pub stage_ceilings: Address,
    /// Places some borgs come back at: those of each stage, by team.
    pub stage_returns: Address,
    /// First and last piece of each stage that fill something.
    pub stage_decor: Address,
    /// Groups of volumes of these pieces, by stage.
    pub stage_decor_volumes: Address,
    /// Files of the lists of obstacles of each stage, for each time of the day.
    pub obstacle_files: Address,
    /// What each kind of obstacle is.
    pub obstacles: Address,
    /// Borgs that show that they have won: two words of flags for each family.
    pub victories: Address,
    /// Parts of the body of each borg, by family.
    pub part_lists: Address,
    /// Lists of the shadows a borg can cast.
    pub shadow_lists: Address,
    /// Number of the list of each borg, by family.
    pub borg_shadows: Address,
    /// Lists of the points of the bodies where a power shows.
    pub power_points: Address,
    /// What each borg becomes with its partners, by family.
    pub fusions: Address,
}
