// The garage warns the player who leaves without any force.
// In these functions, `this` is the garage.

fn warning_open(screen) {
    let settings = screen.values.warning;
    let warning = #{ tick: 0, is_open: true, wait: screen.values.menu.wait, lines: [] };
    warning.panel = put_straight(this.frame_layer, "deck", settings.piece, settings.place);
    for (row, index) in screen.definitions("tables").no_force.rows {
        let text = list_text(this.frame_layer, settings.line, [settings.line.x, settings.line.heights[index], settings.line.depth]);
        text.write(screen.translate(row.text));
        text.visible = false;
        warning.lines.push(text);
    }
    this.warning = warning;
    this.state = "warning";
}

// Waits for the player to have read it.
fn warning_choose(screen) {
    if this.warning.wait > 0 {
        this.warning.wait -= 1;
    } else if screen.pressed("confirm") || screen.pressed("cancel") {
        this.warning.is_open = false;
        this.warning.tick = screen.values.menu.closing;
        this.state = this.before_menu;
    }
}

fn warning_draw(screen) {
    let settings = screen.values.menu;
    if this.warning == () {
        return;
    }
    this.warning.tick = if this.warning.is_open { min(this.warning.tick + 1, settings.open) } else { this.warning.tick - 1 };
    this.warning.panel.shape = max(this.warning.tick, 0);
    for line in this.warning.lines {
        line.visible = this.warning.tick > settings.closing;
    }
    if !this.warning.is_open && this.warning.tick <= 0 {
        for thing in [this.warning.panel] + this.warning.lines {
            this.frame_layer.remove(thing);
        }
        this.warning = ();
    }
}
