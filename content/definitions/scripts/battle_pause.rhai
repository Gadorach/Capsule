// The menu over a battle that has stopped: going on, or giving up.
// In the functions that change it, `this` is the menu.

fn new_battle_pause(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        is_open: false,
        // Port of the player who has stopped the battle, or nothing when it is any control.
        port: (),
        tick: 0,
        choice: 0,
        // Ticks since the choice was accepted, or nothing.
        accepted: (),
        parts: (),
    }
}

fn battle_pause_open(screen, port) {
    let settings = this.settings;
    this.parts = #{};
    for name in ["veil", "board", "band", "gear"] {
        let layer = if name == "veil" { this.layer.fitted("stretched") } else { this.layer };
        this.parts[name] = layer.actor(settings.scene, settings[name].piece);
    }
    for name in ["veil", "board"] {
        this.parts[name].play(0);
        this.parts[name].speed = 0.0;
    }
    let words = [];
    for word in settings.words {
        words.push(this.layer.actor(settings.scene, word.piece));
    }
    this.parts.words = words;
    this.is_open = true;
    this.port = port;
    this.tick = 0;
    this.choice = 0;
    this.accepted = ();
    screen.sound(settings.sounds.open);
    this.battle_pause_draw();
}

fn battle_pause_close() {
    let parts = this.parts;
    for part in [parts.veil, parts.board, parts.band, parts.gear] + parts.words {
        this.layer.remove(part);
    }
    this.parts = ();
    this.is_open = false;
}

// Goes on with the menu, and gives the accepted choice once it has blinked.
fn battle_pause_update(screen) {
    let settings = this.settings;
    let answer = ();
    let pad = battle_pad(screen, this.port);
    this.tick += 1;
    if this.accepted != () {
        this.accepted += 1;
        if this.accepted >= settings.accepted {
            answer = settings.answers[this.choice];
        }
    } else if pad.pressed("start") {
        answer = settings.answers[0];
    } else if this.tick > settings.ready {
        this.battle_pause_choose(screen, pad);
    }
    this.battle_pause_draw();
    answer
}

fn battle_pause_choose(screen, pad) {
    let settings = this.settings;
    let last = settings.answers.len() - 1;
    let choice = this.choice;
    if pad.repeated("down") {
        choice = min(choice + 1, last);
    } else if pad.repeated("up") {
        choice = max(choice - 1, 0);
    }
    if choice != this.choice {
        this.choice = choice;
        screen.sound(settings.sounds.move);
    }
    if pad.pressed("confirm") {
        this.accepted = 0;
        screen.sound(settings.sounds.accept);
    }
}

fn battle_pause_draw() {
    let settings = this.settings;
    let parts = this.parts;
    parts.veil.frame = min(this.tick.to_float() / settings.veil.ticks, 1.0);
    parts.board.frame = min(this.tick, settings.board.ticks);
    let is_ready = this.tick > settings.ready;
    let height = settings.heights[this.choice];
    for part in [parts.band, parts.gear] {
        part.visible = is_ready;
        part.y = height;
    }
    if is_ready {
        parts.gear.turn_z += settings.gear.turn;
    }
    for position in 0..parts.words.len() {
        let word = parts.words[position];
        let age = this.tick - settings.words[position].wait;
        word.visible = age > 0;
        word.height = min(max(age.to_float() / settings.growth, 0.0), 1.0);
        // The first word tells who has stopped the battle, the others are the choices.
        word.look = if position == 0 { this.battle_pause_player() } else { this.battle_pause_look(position - 1) };
    }
}

fn battle_pause_player() {
    if this.port == () { 0 } else { this.port }
}

fn battle_pause_look(choice) {
    let settings = this.settings;
    if choice != this.choice {
        settings.looks.rest
    } else if this.accepted != () && (settings.accepted - this.accepted) / settings.blink % 2 == 1 {
        settings.looks.lit
    } else {
        settings.looks.chosen
    }
}
