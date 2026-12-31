use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use clap::Args;

use super::UnitArgument;
use crate::battle::{BattleSetup, BattleViewError, OPPONENT_TEAM, PLAYER_TEAM};
use crate::settings::SavedBattle;

/// What the battle is made of.
#[derive(Debug, Clone, Args)]
pub struct BattleOptions {
    /// Borgs of the player's team, the player's first, such as `pl0000`, `pl0000:gold` or `pl0000:gold:3`.
    #[arg(
        long,
        global = true,
        env = "CAPSULE_BORGS",
        value_name = "BORG[:COLOUR[:LEVEL]]",
        value_delimiter = ','
    )]
    pub borg: Vec<UnitArgument>,
    /// Borgs the player keeps in reserve, in the order they come.
    #[arg(
        long,
        global = true,
        env = "CAPSULE_RESERVE",
        value_name = "BORG[:COLOUR[:LEVEL]]",
        value_delimiter = ','
    )]
    pub reserve: Vec<UnitArgument>,
    /// Borgs of the other team, or nothing after the option to be alone.
    #[arg(
        long,
        global = true,
        env = "CAPSULE_OPPONENTS",
        value_name = "BORG[:COLOUR[:LEVEL]]",
        value_delimiter = ',',
        num_args = 0..=1
    )]
    pub opponent: Option<Vec<UnitArgument>>,
    /// Place of the battle.
    #[arg(long, global = true, env = "CAPSULE_STAGE")]
    pub stage: Option<DefinitionId>,
    /// Rules of the battle.
    #[arg(long, global = true, env = "CAPSULE_RULES")]
    pub rules: Option<DefinitionId>,
    /// How the camera follows the player.
    #[arg(long, global = true, env = "CAPSULE_CAMERA")]
    pub camera: Option<DefinitionId>,
    /// How the machine plays the other borgs.
    #[arg(long, global = true, env = "CAPSULE_MIND")]
    pub mind: Option<DefinitionId>,
    /// Let the machine play every borg.
    #[arg(long, global = true, env = "CAPSULE_WATCH")]
    pub watch: bool,
}

impl BattleOptions {
    /// Whether an option tells something about the battle.
    pub const fn is_given(&self) -> bool {
        !self.borg.is_empty()
            || !self.reserve.is_empty()
            || self.opponent.is_some()
            || self.stage.is_some()
            || self.watch
    }

    /// The battle asked for, completed with the last one if its choices still exist.
    ///
    /// # Errors
    /// Fails when the content lacks something a battle needs.
    pub fn setup(
        &self,
        library: &ContentLibrary,
        saved: &SavedBattle,
    ) -> Result<BattleSetup, BattleViewError> {
        let mut setup = BattleSetup::first(library)?;
        saved.restore(&mut setup, library);

        let choices = |units: &[UnitArgument]| -> Vec<_> {
            units.iter().map(|UnitArgument(unit)| unit.clone()).collect()
        };
        if !self.borg.is_empty() {
            setup.set_team(PLAYER_TEAM, choices(&self.borg));
        }
        if let Some(opponents) = &self.opponent {
            setup.set_team(OPPONENT_TEAM, choices(opponents));
        }
        setup.reserve = choices(&self.reserve);
        let choices = [
            (&self.stage, &mut setup.stage),
            (&self.rules, &mut setup.rules),
            (&self.camera, &mut setup.camera),
            (&self.mind, &mut setup.mind),
        ];
        for (choice, chosen) in choices {
            if let Some(choice) = choice {
                *chosen = choice.clone();
            }
        }
        setup.is_watched = self.watch;
        Ok(setup)
    }
}
