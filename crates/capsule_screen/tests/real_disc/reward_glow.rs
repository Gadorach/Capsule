//! What shines on the borg that gains power.

use capsule_screen::saved::SavedData;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, shelves};

const REWARDS: &str = "campaign_rewards";
const REWARD: &str = r#"[#{ kind: "power_up", borg: "pl0629", previous: "pl0615", colour: "normal" }]"#;
/// The head of a borg, among the joints every borg shares.
const HEAD: usize = 12;
/// Ticks longer than the whole scene.
const LONGEST: usize = 1500;

#[test]
fn the_eyes_of_the_borg_that_gains_power_shine() {
    for shelf in shelves() {
        let rewards: Dynamic = rhai::Engine::new().eval(REWARD).expect("a valid reward");
        let arguments = Map::from([("rewards".into(), rewards)]);
        let mut run = ScreenRun::open(shelf, REWARDS, &SavedData::default(), arguments);
        assert!(!run.has_something_at(HEAD));
        let shines = (0..LONGEST).any(|_| {
            run.wait(1);
            run.has_something_at(HEAD)
        });
        assert!(shines);
    }
}
