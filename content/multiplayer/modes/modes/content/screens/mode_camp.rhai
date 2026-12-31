// Shows the borgs of the players, who go to the next battle or leave the run for later.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    this.run = run;
    mode_is_told(screen, run);
    let rules = mode_rules(screen, run.mode);
    mode_run_kept(screen, run);
    this.next = ();
    this.board = new_mode_board(screen, values.board);
    let layer = this.board.layer;
    put_words(layer, mode_text(screen, rules.counts, run.round + 1), values.heading);
    if "rivals" in rules && is_boss_round(rules.rivals, run.round) {
        put_words(layer, mode_text(screen, "boss", 0), values.note);
    } else if rules.get("tells_level") ?? false {
        put_words(layer, mode_text(screen, "rivals", mode_ramp(rules.rivals.level, run.round) + 1), values.note);
    }
    let look = screen.definitions("tables").force_look;
    this.view = new_force_view(layer, values.board.scene, "messages", look, values.force);
    this.player = 0;
    this.show_player(screen);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

// The team of one of the players, whose number is told when there are two.
fn show_player(screen) {
    let player = this.run.players[this.player];
    let name = player.name;
    if this.run.players.len() > 1 {
        name = `${mode_text(screen, "player_mark", this.player + 1)} ${name}`;
    }
    let force = squad_force(screen, player.squad, this.run.round + 1, name);
    this.view.view_shows(screen.definitions("borgs"), force, player.squad.len(), "");
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        if !screen.is_fading {
            this.choose(screen, values);
        }
    } else if !screen.is_fading {
        screen.open(this.next.screen, this.next.arguments);
        return;
    }
    this.view.view_draw(this.next == ());
    this.board.board_draw(this.next == ());
}

fn choose(screen, values) {
    let screens = mode_common(screen).screens;
    let first = this.run.players[0].port;
    let port = screen.port(choosing_port(screen, first));
    let count = this.run.players.len();
    if count > 1 && (port.repeated("left") || port.repeated("right")) {
        this.player = (this.player + 1) % count;
        this.show_player(screen);
        screen.sound(values.sounds.move);
    }
    if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.leave(screen, values, screens.choice, #{ mode: this.run.mode, port: first });
    } else if accepts(port) {
        screen.sound(values.sounds.accept);
        this.leave(screen, values, screens.opening, mode_opening(screen, this.run));
    }
}

fn leave(screen, values, next, arguments) {
    this.next = #{ screen: next, arguments: arguments };
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}
