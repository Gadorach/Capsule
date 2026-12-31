use super::Judgement;

/// Points of difference that make a player ten times as likely to win as the other one, as in the ranking of Elo.
const TENFOLD: f64 = 400.0;

/// Points that the first of two players wins, and that the other one loses.
///
/// The less likely the end of the contest was, the more it gives.
#[must_use]
pub fn points_won(points: [i32; 2], judgement: Judgement, step: i32) -> i32 {
    let score = match judgement {
        Judgement::Won(0) => 1.0,
        Judgement::Won(_) => 0.0,
        Judgement::Drawn => 0.5,
        Judgement::Void => return 0,
    };
    let lead = f64::from(points[1]) - f64::from(points[0]);
    let expected = 1.0 / (1.0 + 10_f64.powf(lead / TENFOLD));
    let won = (f64::from(step) * (score - expected)).round();
    // A step always holds what it is multiplied by a share of.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the result is between -step and step"
    )]
    let won = won as i32;
    match judgement {
        // Winning always gives something, and losing always takes something.
        Judgement::Won(0) => won.max(1),
        Judgement::Won(_) => won.min(-1),
        Judgement::Drawn | Judgement::Void => won,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battle_gives_more_when_its_end_is_a_surprise() {
        assert_eq!(points_won([1000, 1000], Judgement::Won(0), 32), 16);
        assert_eq!(points_won([1000, 1000], Judgement::Won(1), 32), -16);
        assert_eq!(points_won([1000, 1000], Judgement::Drawn, 32), 0);
        assert_eq!(points_won([1000, 1400], Judgement::Won(0), 32), 29);
        assert_eq!(points_won([1400, 1000], Judgement::Won(0), 32), 3);
        assert_eq!(points_won([1400, 1000], Judgement::Drawn, 32), -13);
        assert_eq!(points_won([1400, 1000], Judgement::Void, 32), 0);
        assert_eq!(points_won([3000, 0], Judgement::Won(0), 32), 1);
        assert_eq!(points_won([0, 3000], Judgement::Won(1), 32), -1);
        for judgement in [Judgement::Won(0), Judgement::Won(1), Judgement::Drawn] {
            let turned = match judgement {
                Judgement::Won(winner) => Judgement::Won(1 - winner),
                judgement => judgement,
            };
            let own = points_won([1210, 987], judgement, 32);
            assert_eq!(points_won([987, 1210], turned, 32), -own);
        }
    }
}
