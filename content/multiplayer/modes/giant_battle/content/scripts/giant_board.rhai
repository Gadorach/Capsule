// The panels of the giant battle: its places, a column for each team, and its rules.
// In the functions that change them, `this` is one of them.

fn new_giant_board(screen, settings) {
    let layer = bubble_layer(screen, settings);
    let panel = bubble_piece(layer, settings.scene, settings.panel);
    panel.play(0);
    panel.speed = 0;
    #{ settings: settings, layer: layer, panel: panel, words: [], age: 0 }
}

fn places_are_ready() {
    this.age >= this.settings.rest
}

fn places_write(rows) {
    let settings = this.settings;
    for words in this.words {
        this.layer.remove(words);
    }
    this.words = [];
    let next = [0, 0];
    for row in rows {
        let height = settings.top - settings.step * next[row.side];
        next[row.side] += 1;
        let colour = settings.colours[if row.is_player { "player" } else { "machine" }][row.side];
        let left = settings.columns[row.side];
        this.place_write(row.name, settings.name, [left, height, settings.depth], colour);
        if row.force != "" {
            this.place_write(row.force, settings.force, [left + settings.force.side, height, settings.depth], colour);
        }
    }
}

fn place_write(words, look, place, colour) {
    let letter = put_words(this.layer, words, look + #{ place: place });
    letter.paint(colour[0], colour[1], colour[2]);
    this.words.push(letter);
}

fn places_draw() {
    let settings = this.settings;
    this.age += 1;
    this.panel.frame = min(this.age - 1, settings.panel.opening);
    let is_there = this.age >= settings.appearing;
    for words in this.words {
        words.visible = is_there;
    }
}

// The lines are the force of the first player, then what this player can change.
fn new_giant_rules(screen, settings, rules) {
    let layer = bubble_layer(screen, settings);
    let panel = bubble_piece(layer, settings.scene, settings.panel);
    panel.play(0);
    panel.speed = 0;
    #{
        settings: settings,
        layer: layer,
        panel: panel,
        bar: bubble_piece(layer, settings.scene, settings.bar),
        gear: bubble_piece(layer, settings.scene, settings.gear),
        lines: ["force", "fighters", "energy", "minutes", "skill"],
        words: [],
        age: 0,
    }
}

// `chosen` has the position of the choice of each rule.
fn rules_write(screen, rules, chosen) {
    let settings = this.settings;
    for words in this.words {
        this.layer.remove(words);
    }
    this.words = [];
    for (name, index) in this.lines {
        let words = if name == "force" {
            screen.translate(settings.force)
        } else {
            let rule = rules.rules[name];
            let choice = chosen[name];
            let told = if "words" in rule { screen.translate(rule.words[choice]) } else { rule.choices[choice].to_string() };
            `${screen.translate(rule.name)} ${told}`
        };
        let place = [settings.label.side, settings.top - settings.step * index, settings.depth];
        this.words.push(put_words(this.layer, words, settings.label + #{ place: place }));
    }
}

fn rules_draw(line) {
    let settings = this.settings;
    this.age += 1;
    this.panel.frame = min(this.age - 1, settings.panel.opening);
    for (words, index) in this.words {
        let colour = if index == line { settings.colours.chosen } else { settings.colours.aside };
        words.paint(colour[0], colour[1], colour[2]);
    }
    for part in [this.bar, this.gear] {
        part.y = settings.top - settings.step * line;
    }
    this.gear.turn_z += settings.gear.turn;
}
