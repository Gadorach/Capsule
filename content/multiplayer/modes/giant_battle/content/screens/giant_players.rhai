// The players of the giant battle gather and choose what they fight with, until the first one starts it.
// `this.setup` has what is kept from a battle to the next one: the rules, and who is at each controller.

fn start(screen) {
    let values = screen.values;
    let arguments = screen.arguments;
    this.rules = mode_rules(screen, values.mode);
    this.setup = arguments.get("setup") ?? new_giant_setup(screen, this.rules, arguments.get("port") ?? 0);
    // What the players bring, by controller, once they are known.
    this.files = this.setup.players.map(|player| ());
    // The line of the rules the first player is on, which is the one of their own force at first.
    this.line = 0;
    this.next = ();
    this.board = new_mode_board(screen, values.board);
    put_words(this.board.layer, screen.translate(this.rules.name), values.heading);
    this.places = new_giant_board(screen, values.places);
    this.changes = new_giant_rules(screen, values.rules, this.rules);
    this.told = new_mode_bubble(screen, values.told);
    this.shown = ();
    for port in 0..this.setup.players.len() {
        if this.setup.players[port].is_in {
            this.files[port] = giant_file(screen, port);
        }
    }
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        this.players_meet(screen, values);
        if !screen.is_fading && this.places.places_are_ready() {
            this.players_choose(screen, values);
        }
    } else if !screen.is_fading {
        if "plan" in this.next {
            screen.fight(this.next.plan, this.next.screen, this.next.arguments);
        } else {
            screen.open(this.next.screen, this.next.arguments);
        }
        return;
    }
    this.shows(screen, values);
    this.places.places_draw();
    this.changes.rules_draw(this.line);
    this.board.board_draw(this.next == ());
}

// Writes again what has changed.
fn shows(screen, values) {
    let shown = [this.setup.players, this.setup.rules, this.setup.first];
    if this.shown == shown {
        return;
    }
    this.shown = shown;
    let rows = this.giant_rows(screen, giant_places(screen, this.rules, this.setup));
    this.places.places_write(rows);
    this.changes.rules_write(screen, this.rules, this.setup.rules);
    let told = values.told;
    let first = giant_name(screen, this.setup.first);
    let joins = if giant_is_shared(screen) { "" } else { screen.translate(told.joins) };
    let starts = screen.translate(told.starts);
    starts.replace("{0}", first);
    this.told.bubble_tells([screen.translate(told.changes), joins, starts]);
}

// Those who play from other computers are there at once, the others once they ask for it.
fn players_meet(screen, values) {
    for port in 0..this.setup.players.len() {
        let controls = screen.port(port);
        let player = this.setup.players[port];
        if !controls.is_there {
            this.setup.players[port].is_in = false;
            continue;
        }
        let is_other = player.owner != controls.name;
        let joins = if controls.name == "" {
            let count = this.setup.players.filter(|player| player.is_in).len();
            port == this.setup.first || accepts(controls) && count < this.rules.battle.together
        } else {
            true
        };
        if is_other || joins && !player.is_in {
            this.setup.players[port].is_in = false;
            this.setup.players[port] = #{
                is_in: true,
                owner: controls.name,
                name: giant_name(screen, port),
                side: if is_other || player.side == () { giant_side(this.setup) } else { player.side },
                force: if is_other { 0 } else { player.force },
            };
            this.files[port] = giant_file(screen, port);
            // The button that joins does nothing else.
            this.setup.players[port].is_new = true;
            if screen.is_fading == false {
                screen.sound(values.sounds.join);
            }
        }
    }
    if giant_is_shared(screen) {
        this.setup.first = this.setup.players.index_of(|player| player.is_in);
    }
}

fn players_choose(screen, values) {
    let sounds = values.sounds;
    for port in 0..this.setup.players.len() {
        let player = this.setup.players[port];
        if !player.is_in {
            continue;
        }
        if player.is_new {
            this.setup.players[port].is_new = false;
            continue;
        }
        let controls = screen.port(port);
        let is_first = port == this.setup.first;
        let step = if controls.repeated("right") { 1 } else if controls.repeated("left") { -1 } else { 0 };
        if is_first {
            let line = if controls.repeated("down") { 1 } else if controls.repeated("up") { -1 } else { 0 };
            if line != 0 {
                let count = this.changes.lines.len();
                this.line = (this.line + line + count) % count;
                screen.sound(sounds.move);
            }
        }
        if step != 0 {
            if is_first && this.line > 0 {
                this.rule_goes(this.changes.lines[this.line], step);
            } else {
                // The last one stands for any borg of the player.
                let count = this.files[port].forces.len() + 1;
                this.setup.players[port].force = (player.force + step + count) % count;
            }
            screen.sound(sounds.move);
        }
        if controls.pressed("extra") {
            this.changes_side(screen, sounds, port);
        } else if controls.pressed("cancel") {
            screen.sound(sounds.cancel);
            if is_first {
                this.leaves(screen, values, this.giant_way_back(screen, values));
                return;
            }
            if !giant_is_shared(screen) {
                this.setup.players[port].is_in = false;
            }
        } else if is_first && accepts(controls) {
            screen.sound(sounds.accept);
            this.leaves(screen, values, this.giant_battle(screen, values));
            return;
        }
    }
}

fn rule_goes(name, step) {
    let count = this.rules.rules[name].choices.len();
    this.setup.rules[name] = min(max(this.setup.rules[name] + step, 0), count - 1);
}

fn changes_side(screen, sounds, port) {
    let other = 1 - this.setup.players[port].side;
    if this.setup.players.filter(|player| player.is_in && player.side == other).len() < this.places.settings.rows {
        this.setup.players[port].side = other;
        screen.sound(sounds.move);
    } else {
        screen.sound(sounds.refuse);
    }
}

// Where the players come from.
fn giant_way_back(screen, values) {
    if giant_is_shared(screen) {
        #{ screen: values.title, arguments: #{} }
    } else {
        #{ screen: mode_common(screen).screens.choice, arguments: #{ mode: values.mode, port: this.setup.first } }
    }
}

fn giant_battle(screen, values) {
    let places = giant_places(screen, this.rules, this.setup);
    let names = [];
    for port in 0..this.setup.players.len() {
        names.push(#{ name: giant_name(screen, port) });
    }
    #{
        plan: this.giant_plan(screen, places),
        screen: values.battle,
        arguments: #{ setup: this.setup, players: names },
    }
}

fn leaves(screen, values, next) {
    this.next = next;
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}
