// Every player of a party chooses a force on the same screen. The battle starts once all of them are ready.
// `this.setup` has what goes from a battle to the next one: the rules, the players by controller and what they had chosen.

fn start(screen) {
    let values = screen.values;
    this.online = screen.definitions("tables").online;
    this.look = screen.definitions("tables").online_look;
    screen.background(0.0, 0.0, 0.0);
    this.board = new_online_board(screen);
    this.board.kind = "forces";
    this.setup = screen.arguments.get("setup") ?? new_forces_setup(screen, screen.arguments.players);
    this.rules = this.setup.rules;
    this.left = values.seconds * values.ticks_by_second;
    this.next = ();
    this.shown = ();
    this.players = [];
    this.brought = [];
    this.choices = [];
    for port in 0..values.seats {
        this.players.push(#{ kind: "away", place: (), owner: "", card: (), is_ready: false });
        this.brought.push(());
        this.choices.push(#{ name: "", file: port, force: () });
    }
    this.forces_meet(screen);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        this.forces_meet(screen);
        if !screen.is_fading && this.board.board_is_ready() {
            this.forces_choose(screen, this.look.sounds);
        }
        this.left -= 1;
        if this.left <= 0 || this.players.all(|player| player.kind != "joined" || player.is_ready) {
            this.forces_start(screen, values);
        }
    } else if !screen.is_fading {
        screen.open(this.next.screen, this.next.arguments);
        return;
    }
    this.forces_show(screen, values);
    this.board.board_show(screen, this.next == ());
}
