// The last picture of the records.
// In the functions that change it, `this` is the picture.

fn new_records_end(layer, values) {
    let settings = values.end;
    let end = #{
        door: put(layer, values.scene, settings.door.piece, settings.door.place),
        words: put(layer, values.scene, settings.words.piece, settings.words.place),
        state: "waiting",
        tick: 0,
        frame: 0,
        grown: 0,
    };
    put(layer, values.scene, settings.backdrop.piece, settings.backdrop.place);
    end.door.play(0);
    end.door.speed = 0;
    end.door.visible = false;
    end.words.visible = false;
    end
}

// Goes on by a tick, and tells whether everything is over. The player can hurry what waits.
fn end_update(screen, values) {
    let settings = values.end;
    let ticks = settings.ticks;
    this.tick += 1;
    let hurries = screen.pressed("confirm") || screen.pressed("start");
    switch this.state {
        "waiting" => if hurries || this.tick >= ticks.wait {
            this.end_go("opening");
        },
        "opening" => if this.tick >= ticks.opening {
            this.end_go("open");
        },
        "open" => if hurries || this.tick >= ticks.stay {
            this.end_go("closing");
        },
        "closing" => if this.frame >= settings.door.closed {
            this.end_go("closed");
            screen.silence(settings.silence);
        },
        "closed" => if this.tick >= ticks.rest {
            return true;
        },
    }
    this.end_show(settings);
    false
}

fn end_go(state) {
    this.state = state;
    this.tick = 0;
}

fn end_show(settings) {
    if this.state == "waiting" {
        return;
    }
    let is_open = this.state in ["opening", "open"];
    this.door.visible = true;
    this.frame = min(this.frame + 1, if is_open { settings.door.open } else { settings.door.closed });
    this.door.frame = this.frame;
    if !is_open {
        this.grown = max(this.grown - 1, 0);
    } else if this.state == "open" || this.tick >= settings.ticks.words {
        this.grown = min(this.grown + 1, settings.words.ticks);
    }
    this.words.visible = this.grown > 0;
    if this.grown > 0 {
        this.words.size = this.grown.to_float() / settings.words.ticks;
    }
}
