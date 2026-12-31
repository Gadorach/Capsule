// The places of the players of a mode, on the panel of the menus of the story: who plays, and who can still come.
// In the functions that change them, `this` is all of them.

fn new_mode_seats(screen, settings) {
    let layer = bubble_layer(screen, settings);
    let panel = bubble_piece(layer, settings.scene, settings.panel);
    panel.play(0);
    panel.speed = 0;
    let seats = #{ settings: settings, layer: layer, panel: panel, rows: [], age: 0 };
    for port in 0..settings.count {
        let height = settings.top - settings.step * port;
        let gear = bubble_piece(layer, settings.scene, settings.gear);
        gear.y = height;
        seats.rows.push(#{ gear: gear, name: (), state: (), is_there: (), height: height });
    }
    seats
}

fn seats_are_ready() {
    this.age >= this.settings.rest
}

// `ports` has the controllers of those who play.
fn seats_draw(screen, ports) {
    let settings = this.settings;
    this.age += 1;
    this.panel.frame = min(this.age - 1, settings.panel.opening);
    let is_seen = this.age >= settings.appearing;
    for port in 0..this.rows.len() {
        let is_there = ports.contains(port);
        if this.rows[port].is_there != is_there {
            this.rows[port].is_there = is_there;
            if this.rows[port].state != () {
                this.layer.remove(this.rows[port].name);
                this.layer.remove(this.rows[port].state);
            }
            // Somebody else can have come since then.
            let own = told_name(screen, mode_text(screen, "player", port + 1), port);
            let beside = [settings.name.side, this.rows[port].height, settings.depth];
            this.rows[port].name = put_words(this.layer, own, settings.name + #{ place: beside });
            let words = screen.translate(if is_there { settings.ready } else { settings.awaited });
            let place = [settings.state.side, this.rows[port].height, settings.depth];
            this.rows[port].state = put_words(this.layer, words, settings.state + #{ place: place });
        }
        let row = this.rows[port];
        let colour = if is_there { settings.colours.there } else { settings.colours.absent };
        for words in [row.name, row.state] {
            words.visible = is_seen;
            words.paint(colour[0], colour[1], colour[2]);
        }
        row.gear.visible = is_seen && is_there;
        row.gear.turn_z += settings.gear.turn;
    }
}
