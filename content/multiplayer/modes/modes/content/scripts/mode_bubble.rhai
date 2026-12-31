// The panel and the bubble of the menus of the story, where the modes list their choices and tell what they are.
// In the functions that change them, `this` is one of them.

fn bubble_layer(screen, settings) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.sorted = true;
    if "hold" in settings { layer.held(settings.hold) } else { layer }
}

fn bubble_piece(layer, scene, part) {
    let actor = put(layer, scene, part.piece, part.place);
    actor.width = part.scale[0];
    actor.height = part.scale[1];
    actor
}

// The bubble with its lines, which are empty at first.
fn new_mode_bubble(screen, settings) {
    let layer = bubble_layer(screen, settings);
    let bubble = bubble_piece(layer, settings.scene, settings.bubble);
    let lines = [];
    for line in settings.lines {
        let words = layer.write("messages", "");
        words.x = line.place[0];
        words.y = -line.place[1];
        words.size = line.size;
        words.colour = line.colour;
        lines.push(words);
    }
    #{ layer: layer, bubble: bubble, lines: lines, settings: settings }
}

fn bubble_is_shown(is_shown) {
    this.bubble.visible = is_shown;
    for index in 0..this.lines.len() {
        this.lines[index].visible = is_shown;
    }
}

// The letters of a line that is longer than its room are closer.
fn bubble_tells(told) {
    let settings = this.settings;
    for index in 0..this.lines.len() {
        let line = this.lines[index];
        line.write(if index < told.len() { told[index] } else { "" });
        let usual = line.size * settings.advance;
        line.advance = if line.width * usual > settings.room { settings.room / line.width } else { usual };
    }
}

// The panel, whose choices are written one under the other. Each one has its words and whether it is open.
fn new_mode_menu(screen, choices, chosen, settings) {
    let layer = bubble_layer(screen, settings);
    let panel = bubble_piece(layer, settings.scene, settings.panel);
    panel.play(0);
    panel.speed = 0;
    let menu = #{
        settings: settings,
        panel: panel,
        bar: bubble_piece(layer, settings.scene, settings.bar),
        gear: bubble_piece(layer, settings.scene, settings.gear),
        labels: [],
        open: choices.map(|choice| choice.is_open),
        chosen: chosen,
        age: 0,
        // Ticks since the choice was made, which make its label blink.
        beat: 0,
    };
    for choice in choices {
        let written = choice.words.to_upper();
        let label = layer.letter(settings.label.style, written);
        label.size = min(settings.label.size, settings.label.most / layer.letter_width(settings.label.style, written));
        menu.labels.push(label);
    }
    menu
}

fn menu_is_ready() {
    this.age >= this.settings.rest
}

fn menu_goes(step) {
    let count = this.labels.len();
    this.chosen = (this.chosen + step + count) % count;
}

fn menu_accepts() {
    this.beat = 1;
}

fn menu_draw() {
    let settings = this.settings;
    this.age += 1;
    if this.beat > 0 {
        this.beat += 1;
    }
    this.panel.frame = min(this.age - 1, settings.panel.opening);
    let is_there = this.age >= settings.appearing;
    let is_lit = this.beat / settings.blink % 2 == 1;
    let count = this.labels.len();
    let lines = min(settings.lines, count);
    let first = first_seen(0, this.chosen, count, lines);
    // The lines that are seen stand around the middle of the panel.
    let top = settings.panel.place[1] + settings.step * (lines - 1) / 2.0;
    for (label, index) in this.labels {
        let line = index - first;
        label.visible = is_there && line >= 0 && line < lines;
        label.place(settings.label.side, top - settings.step * line, settings.label.depth);
        let colour = if index != this.chosen {
            if this.open[index] { settings.colours.aside } else { settings.colours.locked }
        } else if is_lit {
            settings.colours.lit
        } else {
            settings.colours.chosen
        };
        label.red = colour[0];
        label.green = colour[1];
        label.blue = colour[2];
    }
    let height = top - settings.step * (this.chosen - first);
    for part in [this.bar, this.gear] {
        part.visible = is_there;
        part.y = height;
    }
    this.gear.turn_z += settings.gear.turn;
}
