// Leads a battle of a mode, then goes on with the run or ends it.
// `this` holds the run, whose ticks are counted as long as a battle is there.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    run.ticks += screen.arguments.opening_ticks;
    this.run = run;
    mode_is_told(screen, run);
    this.lead = new_battle_lead(screen, #{});
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    screen.music(challenge_music(screen, run.round + 1, false));
}

fn update(screen) {
    this.run.ticks += 1;
    if screen.runs_battle {
        this.run.run_counts_defeats(screen);
    }
    this.lead.lead_update(screen);
    if this.lead.state != "done" {
        return;
    }
    if !this.lead.is_given_up {
        this.run.run_counts_points(screen);
    }
    this.battle_ends(screen, !this.lead.is_given_up && screen.battle.winner == 0);
}
