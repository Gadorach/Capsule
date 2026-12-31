// Leads the battle of an invasion, which ends the run whatever happens.
// `this` holds the run, whose ticks are counted as long as a battle is there, and what tells the waves.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    run.ticks += screen.arguments.opening_ticks;
    this.run = run;
    mode_is_told(screen, run);
    this.defeated = 0;
    this.lead = new_battle_lead(screen, #{});
    this.layer = screen.layer();
    this.layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.wave.field_of_view);
    this.layer.sorted = true;
    // The number of the wave that is told, its word and the ticks it has been there.
    this.shown = ();
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    screen.music(challenge_music(screen, run.round + 1, true));
}

fn update(screen) {
    let values = screen.values;
    this.run.ticks += 1;
    if screen.runs_battle {
        this.run.run_counts_defeats(screen);
        this.count_waves(screen);
    }
    this.lead.lead_update(screen);
    this.wave_draw(screen, values.wave);
    if this.lead.state != "done" {
        return;
    }
    if !this.lead.is_given_up {
        this.run.run_counts_points(screen);
    }
    this.run.run_ends(screen);
}

// A wave is over once as many enemies are defeated as it brought, whoever has defeated them.
fn count_waves(screen) {
    for event in screen.battle.events {
        if event.kind == "defeated" && screen.battle.units[event.unit].team == 1 {
            this.defeated += 1;
        }
    }
    let again = mode_rules(screen, this.run.mode).waves.again;
    this.run.round = waves_over(this.run.sizes, again, this.defeated);
}

// The number of a wave grows in the middle of the screen, then goes away.
fn wave_draw(screen, settings) {
    let is_told = this.lead.state == "playing" && !this.lead.pause.is_open;
    if is_told && (this.shown == () || this.shown.wave != this.run.round) {
        if this.shown != () {
            this.layer.remove(this.shown.word);
        }
        let word = this.layer.letter(settings.style, mode_text(screen, "waves", this.run.round + 1).to_upper());
        word.place(settings.place[0], settings.place[1], settings.place[2]);
        this.shown = #{ wave: this.run.round, word: word, tick: 0 };
        screen.sound(settings.sound);
        mode_is_told(screen, this.run);
    }
    if this.shown == () {
        return;
    }
    let left = settings.growing + settings.staying + settings.fading - this.shown.tick;
    let word = this.shown.word;
    word.visible = is_told && left > 0;
    if word.visible {
        this.shown.tick += 1;
        word.size = settings.size * min(this.shown.tick * 1.0 / settings.growing, 1.0);
        word.opacity = min(left * 1.0 / settings.fading, 1.0);
    }
}
