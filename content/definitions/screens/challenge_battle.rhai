// Leads a battle of the challenge, then goes to the next one or to the end of the course.
// `this` holds the course that is played, whose ticks are counted as long as a battle is there.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    run.ticks += screen.arguments.opening_ticks;
    this.run = run;
    this.lead = new_battle_lead(screen, #{});
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    let round = run.round + 1;
    screen.music(challenge_music(screen, round, round == challenge_length(screen, run.course)));
}

fn update(screen) {
    this.run.ticks += 1;
    if screen.runs_battle {
        for seat in screen.battle.seats {
            if seat.is_player {
                let borgs = defeated_by(screen, seat.unit).map(|unit| unit.borg);
                this.run.players[seat.position].defeated += borgs;
            }
        }
    }
    this.lead.lead_update(screen);
    if this.lead.state != "done" {
        return;
    }
    let values = screen.values;
    if !this.lead.is_given_up {
        this.count_points(screen, screen.battle);
    }
    let is_won = !this.lead.is_given_up && screen.battle.winner == 0;
    this.run.round += 1;
    if is_won && this.run.round < challenge_length(screen, this.run.course) {
        screen.open(values.opening, challenge_opening(screen, this.run));
    } else {
        screen.open(values.end, #{ run: this.run, is_won: is_won });
    }
}

// Adds what each player has gained in the battle.
fn count_points(screen, report) {
    let tables = screen.definitions("tables");
    let sums = results_sums(report, tables, tables.battle_results.score);
    for seat in report.seats {
        if seat.is_player {
            this.run.players[seat.position].points += sums[seat.unit].total;
        }
    }
}
