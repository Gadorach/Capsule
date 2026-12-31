//! The battle in which the editor tries a borg.

use capsule_content::definition::common::DefinitionId;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::tested_discs::{discs, library};

const TRIAL: &str = "trial_battle";
/// Ticks in which the battle is loaded and its borgs arrive.
const ARRIVAL: usize = 400;

#[test]
fn every_form_of_a_borg_can_be_tried() {
    for disc in discs() {
        let mut game = PlayedSession::played(library(&disc).expect("the content"), UnitThreads::Several)
            .expect("a game");
        let borgs = game.library().borgs.iter();
        let forms = borgs.filter(|(_, borg)| borg.form_of.is_some());
        let forms: Vec<DefinitionId> = forms.map(|(form, _)| form.clone()).collect();
        assert!(!forms.is_empty());
        for form in forms {
            let arguments = format!(r#"#{{ borg: "{form}", is_alone: true }}"#);
            game.open_with(TRIAL, &arguments).expect("the battle");
            for _ in 0..ARRIVAL {
                game.advance(&[])
                    .unwrap_or_else(|error| panic!("{form}: {error:?}"));
            }
            assert!(game.view().is_some(), "{form}");
        }
    }
}
