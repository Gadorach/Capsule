// What the campaign tells of itself at its end.
// In the functions that change it, `this` is what is told.

fn new_records() {
    #{
        // Ticks the player has spent in the campaign.
        ticks: 0,
        // Borgs and parts of borgs the player has gained.
        borgs: 0,
        parts: 0,
        // Battles with each commander, by number: won and lost against the commander, and on the same side.
        won: #{},
        lost: #{},
        beside: #{},
        // Every battle of the player.
        battles: #{ won: 0, lost: 0 },
    }
}

// Counts a battle, `beside` and `against` being the numbers of the commanders who were in it.
fn records_battle(is_won, beside, against) {
    let outcome = if is_won { "won" } else { "lost" };
    this.battles[outcome] += 1;
    for number in beside {
        this.records_add("beside", number);
    }
    for number in against {
        this.records_add(outcome, number);
    }
}

fn records_add(kind, number) {
    this[kind][number.to_string()] = records_count(this[kind], number) + 1;
}

fn records_count(counts, number) {
    let key = number.to_string();
    if key in counts { counts[key] } else { 0 }
}

// Counts rewards. A borg that parts complete counts as one more part too.
fn records_gain(rewards) {
    for reward in rewards {
        if reward.kind != "part" {
            this.borgs += 1;
        }
        if reward.kind != "whole" {
            this.parts += 1;
        }
    }
}

// The sums of the first page, `minute` being the ticks of one.
fn records_sums(minute) {
    let battles = this.battles.won + this.battles.lost;
    let minutes = this.ticks / minute;
    #{
        battles: battles,
        won: this.battles.won,
        lost: this.battles.lost,
        share: if battles == 0 { 0 } else { this.battles.won * 100 / battles },
        borgs: this.borgs,
        parts: this.parts,
        hours: minutes / 60,
        minutes: minutes % 60,
    }
}

// The commander who has fought beside the player the most.
fn records_companion(values) {
    let companion = values.favourite;
    let most = 0;
    for number in 1..=values.commanders {
        let count = records_count(this.beside, number);
        if count > most || count == most && number == values.favourite {
            companion = number;
            most = count;
        }
    }
    companion
}
