//! The opening deployment fixes the result speakers. Wave arrivals can
//! replace their slots before the last blow, so remember the order here.
use super::*;
use std::collections::VecDeque;

#[derive(Debug)]
pub(crate) struct Speakers {
    pub ours: Vec<i64>,
    pub theirs: Vec<i64>,
}

impl Speakers {
    pub fn deployed(lib: &ContentLibrary, battle: &Battle) -> Self {
        let mut speakers = Self {
            ours: vec![0],
            theirs: Vec::new(),
        };
        for (_, unit) in battle.units() {
            let spawn = unit.spawn();
            let Some(n @ 1..=13) = spawn.commander.as_ref().and_then(|id| lib.look_alike(id)) else {
                continue;
            };
            if spawn.team == 0 {
                speakers.ours.push(n);
            } else if speakers.theirs.len() < 2 {
                speakers.theirs.push(n);
            }
        }
        speakers
    }
}

#[derive(Default)]
pub(crate) struct Dialogue {
    waiting: VecDeque<Clip>,
    replies: VecDeque<Clip>,
    left: u32,
}

impl Dialogue {
    pub fn last_words(lib: &ContentLibrary, won: bool, battle: &Battle) -> Self {
        let mut dialogue = Self::default();
        if won
            && battle
                .units()
                .any(|(_, u)| u.profile().base_id().as_str() == "pl0e04")
        {
            dialogue.waiting = Self::final_clips(lib);
        }
        dialogue
    }

    fn final_clips(lib: &ContentLibrary) -> VecDeque<Clip> {
        ["19", "20", "21"]
            .into_iter()
            .filter_map(|key| Clip::recording(lib, 18, key))
            .collect()
    }

    pub fn results(&mut self, lib: &ContentLibrary, speakers: &Speakers, won: bool, seed: u64) {
        // Both lists use the player's verdict in results_speakers.rhai.
        let occasion = if won { "victory" } else { "defeat" };
        let mut rng = fastrand::Rng::with_seed(seed);
        let mut choose = |numbers: &[i64]| {
            numbers
                .iter()
                .filter_map(|&n| {
                    let voice = lib.voices.values().find(|v| v.number == Some(n))?;
                    let key = rng.choice(voice.lines.first()?.get(occasion)?)?;
                    Clip::recording(lib, n, key)
                })
                .collect()
        };
        self.waiting = choose(&speakers.ours);
        self.replies = choose(&speakers.theirs);
        checkpoint!("Result voices: {occasion} {speakers:?}");
    }

    pub fn answer(&mut self) {
        // Confirm replaces the waiting list, leaving an audible line alone.
        self.waiting = std::mem::take(&mut self.replies);
    }

    /// The final camera starts moving as soon as the last sentence starts.
    pub fn advance(&mut self, audio: &mut Audio<'_>) -> bool {
        self.left = self.left.saturating_sub(1);
        if self.left == 0
            && let Some(clip) = self.waiting.pop_front()
            && let Some(cue) = clip.cue(0)
        {
            self.left = clip.ticks;
            audio.send(cue);
            checkpoint!("Verdict voice: speaker={} ticks={}", clip.speaker, clip.ticks);
        }
        self.waiting.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn last_words_release_the_camera_on_the_third_line() -> anyhow::Result<()> {
        let game = super::super::tests::game()?;
        let lib = &game.library;
        let mut audio = Audio::new(lib, None);
        let mut lines = Dialogue {
            waiting: Dialogue::final_clips(lib),
            ..Default::default()
        };
        assert_eq!(lines.waiting.len(), 3);
        let mut frames = [[0.; 2]; 800];
        for i in 0..3 {
            let length = lines.waiting[0].ticks;
            assert!(length > 0);
            let mut audible = false;
            for _ in 0..length {
                assert_eq!(lines.advance(&mut audio), i == 2);
                audio.render_samples(&mut frames);
                audible |= frames.as_flattened().iter().any(|s| s.abs() > 0.001);
            }
            assert!(audible, "Silent sentence {i}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn deployed_commanders_answer_in_order_after_the_current_line() -> anyhow::Result<()> {
        let game = super::super::tests::game()?;
        let lib = &game.library;
        let mut selection = game.defaults();
        selection.mission = Some(4);
        let mut plan = game.setup(selection, 42)?;
        let mut partner = plan.teams[0].commanders[0].clone();
        partner.is_player = false;
        partner.commander = Some("commander_02".parse()?);
        plan.teams[0].commanders.truncate(1);
        plan.teams[0].commanders.push(partner);
        let scene = game.deploy(plan, 42, true)?;
        let speakers = Speakers::deployed(lib, &scene.battle);
        assert_eq!(speakers.ours, [0, 2]);
        assert_eq!(speakers.theirs.len(), 2);
        let mut audio = Audio::new(lib, None);
        for won in [true, false] {
            let mut lines = Dialogue::last_words(lib, won, &scene.battle);
            assert!(lines.waiting.is_empty());
            lines.results(lib, &speakers, won, 42);
            let ids = |clips: &VecDeque<Clip>| clips.iter().map(|c| c.speaker as i64).collect::<Vec<_>>();
            assert_eq!(ids(&lines.waiting), speakers.ours);
            assert_eq!(ids(&lines.replies), speakers.theirs);
            assert!(!lines.advance(&mut audio));
            let first = lines.left;
            assert!(first > 0);
            lines.answer();
            for _ in 1..first {
                assert!(!lines.advance(&mut audio));
                assert_eq!(ids(&lines.waiting), speakers.theirs);
            }
            assert!(!lines.advance(&mut audio));
            assert_eq!(ids(&lines.waiting), speakers.theirs[1..]);
            for _ in 1..lines.left {
                assert!(!lines.advance(&mut audio));
            }
            assert!(lines.advance(&mut audio));
        }
        Ok(())
    }
}
