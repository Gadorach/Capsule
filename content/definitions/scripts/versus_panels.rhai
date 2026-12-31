// The quarters of the screen where the players of the versus choose what they fight with.
// In these functions, `this` is the whole screen. The quarters are behind the room, which the camera goes through.

// Makes the layers of the quarters, in the order of the places.
fn versus_quarters(screen, scene, settings) {
    let quarters = [];
    for corner in settings.quarters {
        let layer = screen.layer();
        layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
        layer.part = corner + settings.quarter;
        layer.light_with(scene);
        layer.has_haze = false;
        layer.sorted = true;
        quarters.push(layer);
    }
    quarters
}

// Fills the quarters with what the player of each place needs.
fn panels_open(screen, values) {
    let tables = screen.definitions("tables");
    let settings = tables.versus_panel;
    this.letters = versus_letters(screen, settings.grid.rows);
    let files = this.brought.map(|file| #{
        name: if file.name == () { "" } else { file.name },
        borgs: file.owned.len(),
        forces: file.forces.len(),
    });
    let random = screen.translate(tables.random_name.rows[0].text);
    let front = this.front;
    let letter = front.write(settings.texts, "A");
    // What a letter of the language takes of the place of a wide one.
    let letter_width = letter.width;
    front.remove(letter);
    this.most_letters = (values.forces.names.most_letters / letter_width).to_int();
    this.panels = [];
    for (layer, place) in this.quarters {
        let player = this.places[place];
        let quarter = #{
            layer: layer,
            scene: settings.scene,
            texts: settings.texts,
            kind: this.players[player].kind,
            side: place % 2,
            files: files,
            stages: this.stages,
            letters: this.letters,
            letter_width: letter_width,
            random: random,
        };
        this.panels.push(new_versus_panel(quarter, settings, tables));
    }
    this.ring = new_versus_ring(front, settings, tables.versus_arrows.rows, tables.versus_ways.rows);
}

// Moves the quarters by one tick.
fn panels_draw(screen, values) {
    let borgs = screen.definitions("borgs");
    let energies = this.setup.rules.energies;
    for place in 0..this.panels.len() {
        let player = this.places[place];
        let choice = this.choices[player];
        if this.players[player].kind != "closed" {
            let energy = energies[place % 2];
            let shown = [choice.file, choice.force, energy];
            if this.panels[place].shown != shown {
                this.panels[place].shown = shown;
                let force = if choice.force != () { this.brought[choice.file].forces[choice.force] };
                this.panels[place].panel_shows(borgs, force, this.choice_paid(values, player), energy);
            }
            if choice.there.members && this.panels[place].rows.is_empty() {
                this.panels[place].members_open(choice.row);
            }
        }
        this.panels[place].panel_draw(screen, choice, this.votes[choice.stage], this.most_letters);
    }
    let owner = this.editor;
    if owner == () {
        this.ring.ring_draw((), [], this.tick);
        return;
    }
    let own = this.players[owner].place;
    let is_open = [];
    for place in 0..4 {
        is_open.push(place == own || this.is_machine(place));
    }
    this.ring.ring_draw(this.choices[owner], is_open, this.tick);
}
