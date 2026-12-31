//! The campaign from the title to its end, each battle being decided without being fought.

use std::collections::BTreeSet;

use capsule_rehearsal::campaign::{
    BattleTally, CampaignPlan, CampaignPlayer, CampaignRecord, LossPlan, MissionStart,
};
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;

use super::screen_run::shelves;
use super::swift_game::SwiftGame;

/// Campaigns after which the difficulty does not rise any more.
const EVERY_LEVEL: u32 = 8;
/// Screens every campaign goes through.
const SCREENS: [&str; 11] = [
    "title",
    "story",
    "opening_film",
    "prologue",
    "campaign",
    "campaign_versus",
    "campaign_battle",
    "campaign_rewards",
    "garage",
    "ending",
    "campaign_records",
];

fn played(shelf: &SceneShelf, campaigns: u32, losses: LossPlan) -> CampaignRecord {
    let plan = CampaignPlan {
        campaigns,
        battle_ticks: 0,
        patience: u32::MAX,
        losses,
        seed: 1,
    };
    let game = SwiftGame::new(shelf, "title", SavedData::default(), 1);
    let mut player = CampaignPlayer::new(game, plan);
    let result = player.play();
    println!("{}", player.record());
    result.unwrap_or_else(|error| panic!("{error:?}"));
    player.record().clone()
}

#[test]
fn the_campaign_goes_from_the_title_to_its_end() {
    for shelf in shelves() {
        let record = played(shelf, 1, LossPlan::First(0));
        for screen in SCREENS {
            assert!(record.screens.contains(screen), "{screen}");
        }
        assert!(!record.missions.is_empty() && !record.events.is_empty() && !record.rewards.is_empty());
    }
}

#[test]
#[ignore = "plays the campaign eight times"]
fn every_level_goes_to_its_end_whatever_is_lost() {
    for shelf in shelves() {
        let record = played(shelf, EVERY_LEVEL, LossPlan::First(1));
        let events = shelf.library().events.iter();
        let opened = events.filter(|(_, event)| !event.unlock.is_empty());
        let unseen: BTreeSet<_> = opened
            .map(|(id, _)| id.to_string())
            .filter(|id| !record.events.contains(id))
            .collect();
        assert!(unseen.is_empty(), "{unseen:?}");
    }
}

#[test]
#[ignore = "plays every mission twice"]
fn every_mission_is_won_and_lost() {
    for shelf in shelves() {
        for start in MissionStart::every(shelf.library()) {
            for losses in 0..=1 {
                let plan = CampaignPlan {
                    campaigns: 0,
                    battle_ticks: 0,
                    patience: u32::MAX,
                    losses: LossPlan::First(losses),
                    seed: 1,
                };
                let game = SwiftGame::new(shelf, "campaign", start.saved(shelf.library()), plan.seed);
                let mut player = CampaignPlayer::new(game, plan);
                let result = player.play_battles(1);
                result.unwrap_or_else(|error| panic!("{} {losses}: {error:?}", start.mission));
                let mission = player.record().missions.get(&start.mission);
                let mission = mission.unwrap_or_else(|| panic!("{} is not played", start.mission));
                let told = BattleTally {
                    wins: 1 - losses,
                    losses,
                };
                assert_eq!(mission.cut, told, "{}", start.mission);
            }
        }
    }
}
