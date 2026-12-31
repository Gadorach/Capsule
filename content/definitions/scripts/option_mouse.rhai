// What the mouse does on the screen of the options.
// In these functions, `this` is the board.

// Goes to what is under the mouse.
fn mouse_reach(screen, sounds, zone) {
    let place = zone.place;
    if zone.act in ["line", "button"] {
        if place != this.line {
            this.line = place;
            this.is_stale = true;
            screen.sound(sounds.move);
        }
    } else if zone.act in ["key", "control"] {
        let keys = this.keys;
        let cell = if zone.act == "key" { place[2] } else { keys.cell };
        if keys.column != place[0] || keys.row != place[1] || keys.cell != cell {
            if keys.column != place[0] {
                this.bar_height = ();
            }
            this.keys.column = place[0];
            this.keys.row = place[1];
            this.keys.cell = cell;
            this.keys_settle();
            this.is_stale = true;
        }
    }
}

fn mouse_press(screen, values, zone, at) {
    let place = zone.place;
    let sounds = values.sounds;
    switch zone.act {
        "page" => if this.pages[place] != this.page {
            this.board_turn(place);
            screen.sound(sounds.move);
        },
        "back" => return "back",
        "button" => {
            screen.sound(sounds.accept);
            return this.page_press(screen, values, this.lines[place]);
        }
        "choice" => this.rows_choose(screen, values, this.lines[place[0]], place[1]),
        "slider" | "rail" => {
            this.held = zone;
            this.mouse_drag(screen, values, at);
        }
        "device" => {
            this.keys.device = place;
            this.keys_settle();
            this.is_stale = true;
            screen.sound(sounds.move);
        }
        "key" => this.keys_press(screen, sounds),
        "reset" => {
            this.keys.row = this.keys_list(this.keys.column).len();
            this.keys_press(screen, sounds);
        }
        _ => (),
    }
    ()
}

// Moves what the mouse holds: the knob of a volume, or a list that goes on.
fn mouse_drag(screen, values, at) {
    let zone = this.held;
    if zone.act == "slider" {
        let line = zone.place[0];
        let left = zone.place[1];
        let long = zone.place[2];
        let share = max(0, min(((at[0] - left) / long * 100.0).round().to_int(), 100));
        if share != this.lines[line].share {
            this.page_slide(screen, values, this.lines[line], share);
        }
        return;
    }
    this.mouse_rail(at);
}
