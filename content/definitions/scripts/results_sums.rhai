// What the results count: shares and points, and what each unit is known for.

// The numbers of every unit of a battle that is over.
fn results_sums(report, tables, score) {
    let all = [];
    for tally in report.tallies {
        let sums = #{
            attacks: tally.attacks,
            threats: tally.threats,
            dodged: max(tally.threats - tally.struck, 0),
            accuracy: 0.0,
            dodges: 0.0,
            defeats: tally.defeats,
            losses: tally.losses,
            ally_losses: tally.ally_losses,
            energy_destroyed: tally.energy_destroyed.to_int(),
            energy_lost: tally.energy_lost.to_int(),
            damage_given: tally.damage_given,
            damage_taken: tally.damage_taken,
            ally_damage: tally.ally_damage,
            bonus: if tally.has_struck_first { score.bonus } else { 0 },
        };
        if tally.attacks > 0 {
            sums.accuracy = 100.0 * tally.hits / tally.attacks;
        }
        if tally.threats > 0 {
            sums.dodges = 100.0 * sums.dodged / (tally.threats + tally.struck_by_chance);
        }
        sums.gains = results_points(tables[score.gains].rows, sums.energy_destroyed);
        sums.costs = results_points(tables[score.costs].rows, sums.energy_lost);
        sums.total = sums.gains + sums.costs + sums.bonus;
        all.push(sums);
    }
    all
}

// The points of the last line an amount reaches.
fn results_points(lines, amount) {
    let points = 0;
    for line in lines {
        if amount < line.from {
            break;
        }
        points = line.points;
    }
    points
}

// The awards of each unit, by the position of the unit.
fn results_awards(report, sums, rules) {
    let awards = [];
    for unit in sums {
        awards.push([]);
    }
    let energies = report.teams.map(|team| team.full_energy);
    let teams = [];
    for position in 0..sums.len() {
        teams.push(report.units[position].team);
    }

    let best = results_best(sums, |unit| if unit.attacks >= rules.attacks && unit.accuracy >= rules.half { [unit.accuracy] } else { () });
    awards.awards_give(best, 0);
    awards.awards_give(results_least_accurate(sums, awards, rules), 1);
    let ruined = [];
    let winners = [];
    for position in 0..sums.len() {
        let unit = sums[position];
        let own = energies[teams[position]].to_int();
        let others = 0;
        for team in 0..energies.len() {
            if team != teams[position] {
                others += energies[team].to_int();
            }
        }
        ruined.push(if unit.energy_lost >= own / 2 { [unit.losses, unit.energy_lost, -unit.dodges] } else { () });
        winners.push(if unit.energy_destroyed >= others / 2 { [unit.defeats, unit.energy_destroyed, unit.accuracy] } else { () });
        if report.winner == teams[position] {
            let clear = rules.clear;
            if unit.damage_given >= clear.damage_given && unit.damage_taken < clear.damage_taken
                && unit.energy_destroyed >= (others * clear.destroyed).to_int() && unit.energy_lost < (own * clear.lost).to_int() {
                awards[position].push(6);
            }
        }
        if unit.damage_given < rules.idle.damage_given && unit.attacks < rules.idle.attacks && unit.threats < rules.idle.threats {
            awards[position].push(7);
        }
    }
    let ruined = results_first(ruined);
    awards.awards_give(ruined, 5);
    let best = results_best_but(sums, ruined, |unit| if unit.threats >= rules.threats && unit.dodges >= rules.half { [unit.dodges] } else { () });
    awards.awards_give(best, 2);
    let worst = results_best(sums, |unit| if unit.threats >= rules.threats && unit.dodges < rules.half { [-unit.dodges, -unit.dodged] } else { () });
    awards.awards_give(worst, 3);
    awards.awards_give(results_first(winners), 4);
    // The last one of those who have hurt their allies has the award.
    let clumsy = ();
    for position in 0..sums.len() {
        if sums[position].ally_damage >= rules.clumsy {
            clumsy = position;
        }
    }
    awards.awards_give(clumsy, 8);
    awards.awards_give_teams(report, sums, teams, rules.careless);
    awards
}

// Here `this` is the list of the awards of each unit.
fn awards_give(position, award) {
    if position != () {
        this[position].push(award);
    }
}

// What the team that has won, and the ones that have lost, are known for.
fn awards_give_teams(report, sums, teams, careless) {
    let most = 0;
    let least = 0;
    for team in 0..report.teams.len() {
        if report.teams[team].burst.total >= report.teams[most].burst.total {
            most = team;
        }
        if report.teams[team].burst.total <= report.teams[least].burst.total {
            least = team;
        }
    }
    let is_careful = true;
    let is_careless = true;
    for position in 0..sums.len() {
        let is_hurting = sums[position].ally_damage >= careless;
        if teams[position] == most && (is_hurting || sums[position].energy_lost > report.teams[most].full_energy.to_int() / 2) {
            is_careful = false;
        }
        if teams[position] == least && !is_hurting {
            is_careless = false;
        }
    }
    for position in 0..sums.len() {
        if report.winner == teams[position] && teams[position] == most && is_careful {
            this[position].push(9);
        }
        if report.winner != teams[position] && teams[position] == least && is_careless {
            this[position].push(10);
        }
    }
}

// The unit with fewer attacks and less accuracy than each one before it.
fn results_least_accurate(sums, awards, rules) {
    let found = ();
    let accuracy = 100.0;
    for position in 0..sums.len() {
        let unit = sums[position];
        if unit.attacks < rules.attacks || unit.accuracy >= rules.half || 0 in awards[position] {
            continue;
        }
        if unit.accuracy < accuracy && (found == () || unit.attacks < sums[found].attacks) {
            found = position;
            accuracy = unit.accuracy;
        }
    }
    found
}

// Position of the unit that has the most of everything, `rank` giving its values or nothing.
fn results_best(sums, rank) {
    results_first(sums.map(rank))
}

fn results_best_but(sums, left_out, rank) {
    let ranks = sums.map(rank);
    if left_out != () {
        ranks[left_out] = ();
    }
    results_first(ranks)
}

// Position of the first list whose values are at least those of all the lists before it, and above one of them.
fn results_first(ranks) {
    let found = ();
    for position in 0..ranks.len() {
        if ranks[position] == () {
            continue;
        }
        if found == () {
            found = position;
            continue;
        }
        let is_above = false;
        let is_under = false;
        for value in 0..ranks[position].len() {
            is_above = is_above || ranks[position][value] > ranks[found][value];
            is_under = is_under || ranks[position][value] < ranks[found][value];
        }
        if is_above && !is_under {
            found = position;
        }
    }
    found
}

// The awards somebody has, in the order they are shown.
fn results_award_order(awards) {
    let order = [];
    for award in 0..11 {
        if awards.some(|own| award in own) {
            order.push(award);
        }
    }
    order
}
