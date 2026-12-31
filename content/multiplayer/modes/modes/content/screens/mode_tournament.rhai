// Shows the bracket, then goes to the next match of the players, or to the end once none of them is left.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    this.run = run;
    mode_is_told(screen, run);
    this.next = ();
    this.duel = next_match(run.bracket);
    if this.duel != () {
        mode_run_kept(screen, run);
    }
    this.board = new_mode_board(screen, values.board);
    put_words(this.board.layer, screen.translate(mode_rules(screen, run.mode).name), values.heading);
    new_mode_tree(screen, this.board.layer, run, values.tree);
    this.told = new_mode_bubble(screen, values.told);
    this.told.bubble_tells(this.told_lines(screen, values.told));
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

// The round, who fights and with which energies, or how it has ended.
fn told_lines(screen, settings) {
    let bracket = this.run.bracket;
    let places = mode_common(screen).texts.places;
    if this.duel == () {
        let champion = bracket.teams[champion_of(bracket)];
        let lines = [mode_text(screen, "champion", champion.name)];
        if champion.player == () {
            lines.push(mode_text(screen, "out", screen.translate(places[this.run.round])));
        }
        return lines;
    }
    let teams = match_teams(bracket, this.duel).map(|team| bracket.teams[team]);
    let against = mode_text(screen, "against", teams[0].name);
    against.replace("{1}", teams[1].name);
    let energies = screen.translate(settings.energies);
    energies.replace("{0}", squad_energy(screen, teams[0].squad).to_string());
    energies.replace("{1}", squad_energy(screen, teams[1].squad).to_string());
    [screen.translate(places[this.run.round]), against, energies]
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        if !screen.is_fading {
            this.choose(screen, values);
        }
    } else if !screen.is_fading {
        this.goes_on(screen);
        return;
    }
    this.board.board_draw(this.next == ());
}

fn choose(screen, values) {
    let port = screen.port(choosing_port(screen, this.run.players[0].port));
    // Nothing is left to do once the tournament is over.
    if accepts(port) || port.pressed("cancel") && this.duel == () {
        screen.sound(values.sounds.accept);
        this.leave(screen, values, "going");
    } else if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.leave(screen, values, "leaving");
    }
}

fn leave(screen, values, next) {
    this.next = next;
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}

fn goes_on(screen) {
    let screens = mode_common(screen).screens;
    let run = this.run;
    if this.next == "leaving" {
        screen.open(screens.choice, #{ mode: run.mode, port: run.players[0].port });
    } else if this.duel == () {
        run.run_ends(screen);
    } else {
        run.there = match_players(run.bracket);
        screen.open(screens.opening, mode_opening(screen, run));
    }
}
