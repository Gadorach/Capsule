use std::time::Duration;

/// How often something can be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowanceRule {
    /// How many times in a row.
    pub most: u32,
    /// Time after which it can be done once more.
    pub renewal: Duration,
}

impl AllowanceRule {
    /// How often a computer says something to another one, apart from what it plays.
    pub const TALK: Self = Self {
        most: 60,
        renewal: Duration::from_millis(200),
    };
    /// How often a player is told which parties everybody may come into.
    pub const SEARCH: Self = Self {
        most: 4,
        renewal: Duration::from_secs(1),
    };
}

/// How many times something can still be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Allowance {
    /// When everything that has been done is forgotten.
    forgotten_at: Duration,
}

impl Allowance {
    /// Does something once more at a moment, unless it has been done too often.
    pub fn spend(&mut self, rule: AllowanceRule, now: Duration) -> bool {
        let next = self.forgotten_at.max(now) + rule.renewal;
        let is_allowed = next <= now + rule.renewal * rule.most;
        if is_allowed {
            self.forgotten_at = next;
        }
        is_allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_done_too_often_waits() {
        let rule = AllowanceRule {
            most: 3,
            renewal: Duration::from_secs(10),
        };
        let mut allowance = Allowance::default();
        let start = Duration::from_secs(100);
        let spent = [(); 5].map(|()| allowance.spend(rule, start));
        assert_eq!(spent, [true, true, true, false, false]);
        assert!(!allowance.spend(rule, start + Duration::from_secs(9)));
        assert!(allowance.spend(rule, start + Duration::from_secs(10)));
        assert!(!allowance.spend(rule, start + Duration::from_secs(10)));
    }
}
