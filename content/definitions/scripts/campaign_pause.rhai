// The menu over the map: going back, saving or leaving.
// In the functions that change it, `this` is the menu.

fn new_campaign_pause(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        is_open: false,
        tick: 0,
        choice: 0,
        // Ticks since the choice was accepted, or nothing.
        accepted: (),
        parts: (),
    }
}

fn pause_open() {
    let settings = this.settings;
    let parts = #{
        board: put(this.layer, settings.scene, settings.board.piece, settings.board.place),
        band: put(this.layer, settings.scene, settings.band.piece, settings.band.place),
        gear: put(this.layer, settings.scene, settings.gear.piece, settings.gear.place),
        choices: [],
    };
    parts.board.play(0);
    parts.board.speed = 0.0;
    for choice in settings.choices {
        parts.choices.push(put(this.layer, settings.scene, choice.piece, choice.place));
    }
    this.parts = parts;
    this.is_open = true;
    this.tick = 0;
    this.choice = 0;
    this.accepted = ();
    this.pause_draw();
}

fn pause_close() {
    let parts = this.parts;
    for part in [parts.board, parts.band, parts.gear] + parts.choices {
        this.layer.remove(part);
    }
    this.parts = ();
    this.is_open = false;
}

// Goes on with the menu, and gives the accepted choice once it has blinked.
fn pause_update(screen, sounds) {
    let settings = this.settings;
    let answer = ();
    this.tick += 1;
    if this.accepted != () {
        this.accepted += 1;
        if this.accepted > settings.accepted {
            answer = this.choice;
        }
    } else if this.tick > settings.ticks {
        answer = this.pause_choose(screen, sounds);
    }
    this.pause_draw();
    answer
}

fn pause_choose(screen, sounds) {
    if screen.pressed("confirm") {
        this.accepted = 0;
        screen.sound(sounds.accept);
    } else if screen.pressed("cancel") || screen.pressed("start") {
        screen.sound(sounds.cancel);
        return 0;
    } else {
        let count = this.settings.choices.len();
        let choice = this.choice;
        if screen.repeated("down") {
            choice += 1;
        } else if screen.repeated("up") {
            choice += count - 1;
        }
        choice %= count;
        if choice != this.choice {
            this.choice = choice;
            screen.sound(sounds.move);
        }
    }
}

fn pause_draw() {
    let settings = this.settings;
    this.parts.board.frame = min(this.tick, settings.opening);
    let is_shown = this.tick >= settings.shown;
    let height = settings.heights[this.choice];
    this.parts.band.visible = is_shown;
    this.parts.band.y = height;
    this.parts.gear.visible = is_shown;
    this.parts.gear.y = height;
    this.parts.gear.turn_z += settings.gear.turn;
    for position in 0..this.parts.choices.len() {
        let choice = this.parts.choices[position];
        choice.visible = is_shown;
        choice.look = if position != this.choice {
            settings.looks.rest
        } else if this.accepted != () && (this.accepted / settings.blink) % 2 == 1 {
            settings.looks.lit
        } else {
            settings.looks.chosen
        };
    }
}
