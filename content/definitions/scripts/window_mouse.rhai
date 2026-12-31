// What the mouse does on a menu on the whole window, where every place it can do something is a zone of the board.
// The menu tells it with `mouse_reach`, `mouse_press` and `mouse_drag`.
// In these functions, `this` is the board.

// Follows the mouse, and gives what the menu has to do.
fn mouse_update(screen, values) {
    let pointer = screen.pointer;
    let before = this.pointer;
    this.pointer = pointer;
    if pointer == () || this.spread == () || this.opened < this.look.opening {
        this.held = ();
        return ();
    }
    let at = [
        pointer.x * this.look.size[0] / 2.0 * this.spread[0],
        pointer.y * this.look.size[1] / 2.0 * this.spread[1],
    ];
    if !pointer.is_down {
        this.held = ();
    }
    if this.held != () {
        this.mouse_drag(screen, values, at);
        return ();
    }
    // A mouse that rests leaves the choice to the other controls.
    if before != () && before.x == pointer.x && before.y == pointer.y && !pointer.is_pressed {
        return ();
    }
    for zone in this.zones {
        if abs(at[0] - zone.middle[0]) <= zone.size[0] / 2.0 && abs(at[1] - zone.middle[1]) <= zone.size[1] / 2.0 {
            this.mouse_reach(screen, values.sounds, zone);
            if pointer.is_pressed {
                let asked = this.mouse_press(screen, values, zone, at);
                // A line has other zones over it.
                if zone.act != "line" && zone.act != "control" {
                    return asked;
                }
            }
        }
    }
    ()
}

// Moves a list that goes on with its rail, which the mouse holds.
fn mouse_rail(at) {
    let zone = this.held;
    let share = (zone.middle[1] + zone.size[1] / 2.0 - at[1]) / zone.size[1];
    let last = this.lines.len() - this.rows;
    let first = max(0, min((share * last).round().to_int(), last));
    if first != this.first {
        this.first = first;
        this.line = max(first, min(this.line, first + this.rows - 1));
        this.is_stale = true;
    }
}
