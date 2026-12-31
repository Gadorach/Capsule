/// How the campaign is played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampaignPlan {
    /// Campaigns to finish, one after the other.
    pub campaigns: u32,
    /// Ticks after which a battle is cut short.
    pub battle_ticks: u32,
    /// Defeats of a mission after which its battles are cut short as soon as they can be.
    pub patience: u32,
    /// Which of the battles that are cut short are lost.
    pub losses: LossPlan,
    /// What the luck of the player comes from.
    pub seed: u64,
}

/// Which battles are lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LossPlan {
    /// The first ones of each mission of each campaign.
    First(u32),
    /// Some of them, by luck.
    Share(f32),
}
