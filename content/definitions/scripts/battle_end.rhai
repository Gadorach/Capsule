// What is seen of a battle once it is over: the last blow, the one who has given it, and the results.
// In the functions that change it, `this` is the lead of the battle.

fn lead_finish(screen) {
    screen.runs_battle = false;
    screen.plays_battle = false;
    // From now on only the interface is heard, besides the voices that have already started.
    screen.end_sounds();
    screen.hears_battle = false;
    screen.sound(this.settings.sounds.over);
    screen.silence(this.settings.ticks.fade);
    this.panel.banner.banner_show("over");
    this.lead_becomes("over");
}

fn lead_update_end(screen) {
    let ticks = this.settings.ticks;
    switch this.state {
        "over" => {
            if this.tick >= ticks.over {
                if screen.battle.winner == () && screen.battle.ticks_left == 0 {
                    this.panel.banner.banner_show("draw");
                }
                this.lead_becomes("verdict");
            }
        }
        "verdict" => {
            if this.tick >= ticks.verdict {
                screen.battle_shot = "blow";
                this.panel.banner.banner_hide();
                screen.music(this.settings.musics[if lead_is_won(screen.battle) { "won" } else { "lost" }]);
                this.unsaid = lead_last_words(screen.battle, this.about);
                this.lead_becomes("blow");
            }
        }
        "blow" => {
            if this.tick >= ticks.blow && this.lead_has_spoken(screen) {
                this.lead_becomes("slow");
            }
        }
        "slow" => {
            screen.runs_battle = this.tick % this.settings.slow.pace == 0;
            if this.tick >= ticks.slow {
                screen.runs_battle = true;
                this.lead_becomes("usual");
            }
        }
        "usual" => {
            if this.tick >= ticks.usual {
                if lead_has_striker(screen.battle) {
                    screen.runs_battle = false;
                    screen.battle_shot = "striker";
                    this.lead_becomes("striker");
                } else {
                    this.lead_show_results(screen);
                }
            }
        }
        "striker" => {
            if this.tick >= ticks.striker {
                this.lead_show_results(screen);
            }
        }
        "results" => {
            if this.results.results_update(screen) {
                this.tick = 0;
            }
            if this.results.is_read || this.tick >= ticks.patience {
                this.lead_leave(screen, ticks.fade);
            }
        }
    }
}

// What the enemy that has just lost says, or nothing.
fn lead_last_words(report, about) {
    if !("last_words" in about) || !lead_is_won(report) {
        return [];
    }
    let words = about.last_words;
    if report.units.some(|unit| unit.borg == words.borg) { words.clips } else { [] }
}

// Lets that enemy say its sentences one after the other, and tells whether the last one has started.
fn lead_has_spoken(screen) {
    if this.unsaid.is_empty() {
        return true;
    }
    let speaker = this.about.last_words.speaker;
    if screen.voices.some(|voice| voice.speaker == speaker) {
        return false;
    }
    screen.voice(speaker, this.unsaid.shift());
    this.unsaid.is_empty()
}

fn lead_show_results(screen) {
    screen.runs_battle = true;
    screen.battle_shot = "units";
    this.results = new_battle_results(screen, this.about);
    this.lead_becomes("results");
}

// Whether the last blow has been given by a unit that is still there.
fn lead_has_striker(report) {
    let blow = report.last_blow;
    if blow == () || blow.striker == () || blow.striker == blow.victim {
        return false;
    }
    let striker = report.units[blow.striker];
    striker.is_there && !striker.is_defeated
}

// The music of the defeat is only for players who have lost together.
fn lead_is_won(report) {
    let teams = [];
    let players = 0;
    for seat in report.seats {
        if seat.is_player {
            players += 1;
            let team = report.units[seat.unit].team;
            if !(team in teams) {
                teams.push(team);
            }
        }
    }
    players > 2 || teams.len() > 1 || report.winner == teams[0]
}
