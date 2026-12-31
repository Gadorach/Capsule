// What the players choose in the challenge: a course, how many they are, what they own and a force.
// In these functions, `this` is the whole screen.

// Position of the player who chooses.
fn chooser() {
    max(this.players.len() - 1, 0)
}

fn chooser_port() {
    if this.players.is_empty() { this.first } else { this.players[this.chooser()].port }
}

fn course_choose(screen, values) {
    let port = this.ports[choosing_port(screen, this.first)];
    let last = screen.definitions("tables").challenge_rounds.rows.len() - 1;
    let step = repeated_step(port, "left", "right", values.repeat);
    let course = min(max(this.course + step, 0), last);
    if course != this.course {
        this.course = course;
        screen.sound(values.sounds.move);
    }
    if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.ask_to_leave("choosing", [port]);
    } else if accepts(port) {
        this.page_is_accepted(screen, values, "course");
    }
}

fn players_choose(screen, values) {
    let port = this.ports[choosing_port(screen, this.first)];
    let step = repeated_step(port, "left", "right", values.repeat);
    if step != 0 && (step > 0) != this.is_pair {
        this.is_pair = step > 0;
        screen.sound(values.sounds.move);
    }
    if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        if values.first_page == "players" {
            this.ask_to_leave("choosing", [port]);
        } else {
            this.pages.players.is_active = false;
            this.page_goes("players", "course");
        }
    } else if accepts(port) {
        this.page_is_accepted(screen, values, "players");
    }
}

// The controllers of those who can load a file: the one of the first player, or those that nobody has yet.
fn loading_ports(screen) {
    let waiting = [];
    let first = choosing_port(screen, this.first);
    for (port, number) in this.ports {
        if (number == first) == (this.players.len() == 1) {
            waiting.push(number);
        }
    }
    waiting
}

// The second player joins with the button that says what he owns.
fn loading_choose(screen, values) {
    let sounds = values.sounds;
    let waiting = this.loading_ports(screen);
    let ports = this.ports;
    let who = |button| waiting.filter(|number| ports[number].pressed(button));
    let leaving = who.call("cancel");
    if !leaving.is_empty() {
        screen.sound(sounds.cancel);
        this.ask_to_leave("choosing", [ports[leaving[0]]]);
        return;
    }
    let player = this.chooser();
    let loading = who.call("confirm");
    if !loading.is_empty() {
        if player >= values.files.len() || brought_campaign(screen, values.files[player]) == () {
            screen.sound(sounds.refuse);
            return;
        }
        this.players[player].port = loading[0];
        this.pages.loading.is_active = false;
        screen.sound(sounds.accept);
        this.waits("reading", values.reading);
        return;
    }
    let starting = who.call("start");
    if !starting.is_empty() {
        this.players[player].port = starting[0];
        // The second player shares what the first one owns.
        this.challenge_owns(screen, if player > 0 { this.stocks[0] }, ());
        this.page_is_accepted(screen, values, "loading");
    }
}

fn loading_read(screen, values) {
    this.challenge_owns(screen, brought_campaign(screen, values.files[this.chooser()]), ());
    this.page_accepts("loading");
    this.waits("leaving", values.leaving);
}

// The player who chooses has a stock, or what one starts with when there is none.
// The force that has a number is the chosen one, or the first one that has borgs.
fn challenge_owns(screen, stock, number) {
    let player = this.chooser();
    this.stocks.truncate(player);
    this.stocks.push(brought_stock(screen, stock));
    this.files.truncate(player);
    this.files.push(brought_file(screen, this.stocks[player]));
    let chosen = 0;
    for (force, position) in this.files[player].forces {
        if force.number == number {
            chosen = position;
        }
    }
    this.players[player].force = chosen;
}

// The force of the player who chooses, or nothing when it is drawn at random. Without any force, an empty one is shown.
fn chosen_force() {
    let player = this.chooser();
    let force = this.players[player].force;
    if force == () {
        return;
    }
    if force < this.files[player].forces.len() {
        this.files[player].forces[force]
    } else {
        #{ number: 1, name: "", units: [], cost: 0 }
    }
}

// How many borgs of a force the energy of the course pays for.
fn challenge_paid(screen, force) {
    brought_paid(force.units, this.challenge_energy(screen), [1, 1])
}

// How many players there are once they have all joined.
fn players_awaited(screen) {
    if this.is_pair { 2 } else { 1 }
}

// The page after the one whose choice is accepted. The next player chooses after the one who has just done so.
fn challenge_goes_on(screen, values) {
    switch this.page {
        "course" => this.page_goes("course", "players"),
        "players" => this.players_go_on(screen, values),
        "loading" => this.page_goes("loading", "force"),
        "force" => if this.players.len() < this.players_awaited(screen) {
            this.pages.loading.is_accepted = false;
            this.page_goes("force", "loading");
            this.pages.force.is_accepted = false;
            this.players.push(#{ port: (), force: 0 });
        } else {
            this.challenge_is_ready(values);
        },
    }
}

// What the players who come to the first page have already chosen, which is nothing when it asks how many they are.
fn players_begin(screen) {
}

// Whether the players would lose what they have chosen when they leave.
fn players_would_lose(screen) {
    !this.players.is_empty()
}

fn players_go_on(screen, values) {
    this.players.push(#{ port: this.first, force: 0 });
    this.page_goes("players", "loading");
}

fn challenge_is_ready(values) {
    this.page = "starting";
    this.waits("going", values.starting);
}

// The screen the players go to when they leave, and what it is given.
fn challenge_left(screen, values) {
    #{ screen: values.title, arguments: #{ selected: values.title_choice } }
}

// The energy each player of the course has.
fn challenge_energy(screen) {
    screen.definitions("tables").challenge_energies.rows[this.course].energy
}

// Goes to another force, the one before the first being drawn at random.
fn force_choose(screen, values) {
    let sounds = values.sounds;
    let player = this.chooser();
    let port = this.ports[choosing_port(screen, this.players[player].port)];
    let step = repeated_step(port, "left", "right", values.repeat);
    let force = this.players[player].force;
    if step != 0 {
        let count = this.files[player].forces.len() + 1;
        let next = ((if force == () { 0 } else { force + 1 }) + step + count) % count;
        let chosen = if next > 0 { next - 1 };
        if chosen != force {
            this.players[player].force = chosen;
            screen.sound(sounds.move);
        }
    }
    if port.pressed("cancel") {
        screen.sound(sounds.cancel);
        this.ask_to_leave("choosing", [port]);
    } else if port.pressed("extra") {
        screen.sound(sounds.accept);
        this.leaves(screen, values.fade, this.challenge_garage(screen, values));
    } else if accepts(port) {
        let force = this.chosen_force();
        if force == () || this.challenge_paid(screen, force) > 0 {
            this.page_is_accepted(screen, values, "force");
        } else {
            screen.sound(sounds.refuse);
        }
    }
}

// The garage, which gives back what the player owns once its forces are changed.
fn challenge_garage(screen, values) {
    let force = this.chosen_force();
    let stock = this.stocks[this.chooser()];
    stock.force = if force == () { 0 } else { force.number - 1 };
    let setup = #{
        first: this.first,
        course: this.course,
        is_pair: this.is_pair,
        players: this.players,
        stocks: this.stocks,
    };
    #{
        screen: values.garage,
        arguments: #{
            limit: this.challenge_energy(screen),
            stock: stock,
            back: #{ screen: values.challenge, arguments: screen.arguments + #{ setup: setup } },
        },
    }
}

// The first battle of the course, with the borgs the players bring.
fn challenge_starts(screen, values) {
    let run = new_challenge_run(this.course, this.challenge_squads(screen, values));
    #{ screen: values.opening, arguments: challenge_opening(screen, run) }
}

// The players who start, each with a controller, a squad and the name of its force.
fn challenge_squads(screen, values) {
    let energy = this.challenge_energy(screen);
    let players = [];
    for (player, position) in this.players {
        let file = this.files[position];
        let force = if player.force == () { () } else { file.forces[player.force] };
        let squad = if force == () {
            drawn_squad(screen, [file.owned], energy, [1, 1], values.most_units)
        } else {
            force.units.extract(0, brought_paid(force.units, energy, [1, 1]))
        };
        if force == () && squad.is_empty() {
            squad.push(file.spare);
        }
        players.push(#{
            port: player.port,
            squad: squad.map(|unit| #{ borg: unit.borg, colour: unit.colour, level: unit.level }),
            name: if force == () { this.board.random } else { force.name },
        });
    }
    players
}
