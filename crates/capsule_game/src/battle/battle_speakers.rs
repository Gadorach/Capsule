use std::collections::BTreeMap;

use capsule_content::definition::audio::VoiceRules;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::BattleUnit;
use capsule_simulation::unit::UnitSound;

use crate::audio::UnitSpeaker;

/// Who speaks for the units of a battle.
#[derive(Debug)]
pub(super) struct BattleSpeakers {
    rules: VoiceRules,
    /// Voice of each commander who speaks for their borgs.
    commanders: BTreeMap<DefinitionId, i64>,
    /// Whether the player and the commanders speak.
    leaders_speak: bool,
}

impl BattleSpeakers {
    /// The speakers of a battle whose leaders speak for their borgs, or not.
    pub(super) fn new(library: &ContentLibrary, rules: VoiceRules, leaders_speak: bool) -> Self {
        let commanders = library.commanders.keys().filter_map(|id| {
            let number = library.look_alike(id)?;
            (number < rules.commanders).then(|| (id.clone(), number))
        });
        Self {
            rules,
            commanders: commanders.collect(),
            leaders_speak,
        }
    }

    /// Whether something a unit does is heard, the talks being for the battles whose leaders speak.
    pub(super) const fn hear(&self, sound: &UnitSound) -> bool {
        self.leaders_speak || !matches!(sound, UnitSound::Words(words) if words.is_talk)
    }

    /// Who speaks for a unit.
    pub(super) fn of(&self, unit: &BattleUnit) -> UnitSpeaker {
        let spawn = unit.spawn();
        let leader = match &spawn.commander {
            Some(commander) => self.commanders.get(commander).copied(),
            None => spawn.mind.is_none().then_some(self.rules.player),
        };
        UnitSpeaker {
            leader: leader.filter(|_| self.leaders_speak),
            borg: (!unit.profile().borg.sounds.is_mute).then_some(self.rules.borgs),
            manner: spawn.manner,
        }
    }
}
