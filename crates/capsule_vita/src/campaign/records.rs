//! Statistics for one playthrough. Inventory changes after a receipt (for
//! example, discarding a borg) do not change the number of rewards earned.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Commander {
    pub won: u32,
    pub lost: u32,
    pub beside: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    pub ticks: u64,
    pub borgs: u32,
    pub parts: u32,
    pub commanders: [Commander; 13],
}

impl Records {
    pub(super) fn gain(&mut self, rewards: &[Reward]) {
        // Match records_gain in campaign_records.rhai, including separate
        // receipts for the final crystal and its completed borg.
        for reward in rewards {
            if !matches!(reward.kind, RewardKind::Part(_)) {
                self.borgs = self.borgs.saturating_add(1);
            }
            if reward.kind != RewardKind::Whole {
                self.parts = self.parts.saturating_add(1);
            }
        }
    }

    pub fn battle(&mut self, game: &Game, scene: &crate::game::Match, won: bool) {
        self.ticks = self.ticks.saturating_add(scene.timing.ticks);
        let mut fought = [[false; 13]; 2];
        let mut remember = |side: usize, number: usize| {
            if side < 2 && (1..=13).contains(&number) {
                fought[side][number - 1] = true;
            }
        };
        if let Some(partner) = scene.partner {
            remember(0, partner);
        }
        for (side, id) in &scene.commanders {
            if let Some(n) = game.library.commanders.get(id).and_then(|c| c.number) {
                remember(*side, n as usize);
            }
        }
        self.count(won, fought);
    }

    fn count(&mut self, won: bool, fought: [[bool; 13]; 2]) {
        for (index, commander) in self.commanders.iter_mut().enumerate() {
            if fought[0][index] {
                commander.beside = commander.beside.saturating_add(1);
            }
            if fought[1][index] {
                let total = if won {
                    &mut commander.won
                } else {
                    &mut commander.lost
                };
                *total = total.saturating_add(1);
            }
        }
    }

    pub fn companion(&self, favourite: usize) -> usize {
        let mut best = favourite;
        let mut most = 0;
        for (i, c) in self.commanders.iter().enumerate() {
            if c.beside > most || (c.beside == most && i + 1 == favourite) {
                best = i + 1;
                most = c.beside;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_each_side_and_prefers_the_favourite_only_in_a_tie() {
        let mut records = Records::default();
        assert_eq!(records.companion(2), 2);
        let mut teams = [[false; 13]; 2];
        teams[0][12] = true;
        teams[1][3] = true;
        teams[1][8] = true;
        records.count(false, teams);
        assert_eq!(records.companion(2), 13);
        teams[0][12] = false;
        teams[0][1] = true;
        records.count(true, teams);
        assert_eq!(records.companion(2), 2);
        for i in [3, 8] {
            let c = &records.commanders[i];
            assert_eq!((c.won, c.lost, c.beside), (1, 1, 0));
        }
    }

    #[test]
    fn each_receipt_counts_as_in_the_desktop_campaign() {
        let mut records = Records::default();
        records.gain(
            &[
                RewardKind::Whole,
                RewardKind::Part(2),
                RewardKind::Combined(2),
                RewardKind::PowerUp,
            ]
            .map(|kind| Reward {
                kind,
                borg: "pl0000".parse().unwrap(),
                colour: "normal".into(),
            }),
        );
        assert_eq!((records.borgs, records.parts), (3, 3));
    }
}
