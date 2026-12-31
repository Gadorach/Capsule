// The players of a mode join, each with a controller, until the first one starts.
// `this` holds the controllers of those who play, in their order.

fn start(screen) {
    let values = screen.values;
    let arguments = screen.arguments;
    this.mode = arguments.mode;
    this.first = arguments.port;
    this.ports = arguments.get("ports") ?? [this.first];
    this.next = ();
    let rules = mode_rules(screen, this.mode);
    this.board = new_mode_board(screen, values.board);
    put_words(this.board.layer, screen.translate(rules.name), values.heading);
    this.seats = new_mode_seats(screen, values.seats);
    this.told = new_mode_bubble(screen, values.told);
    this.tells_first(screen);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

// What the mode is, and which player starts it.
fn tells_first(screen) {
    let story = screen.translate(mode_rules(screen, this.mode).story);
    let starts = screen.translate(screen.values.told.starts);
    starts.replace("{0}", (this.first + 1).to_string());
    this.told.bubble_tells(story.split("\n") + [starts]);
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        if !screen.is_fading && this.seats.seats_are_ready() {
            this.players_join(screen, values);
        }
    } else if !screen.is_fading {
        screen.open(this.next.screen, this.next.arguments);
        return;
    }
    this.seats.seats_draw(screen, this.ports);
    this.board.board_draw(this.next == ());
}

fn players_join(screen, values) {
    let screens = mode_common(screen).screens;
    let former = this.first;
    let first = choosing_port(screen, former);
    if first != former {
        // Whoever led the others has left, and another one does it.
        this.ports.retain(|port| port != former && port != first);
        this.ports.push(first);
        this.ports.sort();
        this.first = first;
        this.tells_first(screen);
    }
    for number in 0..values.seats.count {
        let port = screen.port(number);
        let is_there = this.ports.contains(number);
        if port.pressed("cancel") {
            screen.sound(values.sounds.cancel);
            if number == this.first || !is_there {
                this.leave(screen, values, #{ screen: screens.choice, arguments: #{ mode: this.mode, port: this.first } });
                return;
            }
            this.ports.retain(|other| other != number);
        } else if accepts(port) {
            if !is_there {
                screen.sound(values.sounds.join);
                this.ports.push(number);
                this.ports.sort();
            } else if number == this.first {
                screen.sound(values.sounds.accept);
                this.leave(screen, values, this.players_start(screen, screens));
                return;
            }
        }
    }
}

// The players choose their forces, or start at once in a mode that gives them their borgs.
fn players_start(screen, screens) {
    if "force" in mode_rules(screen, this.mode) {
        return #{ screen: screens.join, arguments: #{ mode: this.mode, port: this.first, ports: this.ports } };
    }
    run_goes_on(screen, new_mode_run(screen, this.mode, drawn_players(screen, this.mode, this.ports)))
}

fn leave(screen, values, next) {
    this.next = next;
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}
