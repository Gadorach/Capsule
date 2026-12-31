// The quarters of the screen where the players of the campaign choose what they fight with.
// In these functions, `this` is the whole screen.

fn quarters_begin(screen) {
    let values = screen.values;
    let settings = screen.definitions("tables").versus_panel;
    settings.does.joined = values.forces.does;
    settings.hints.rows.joined = values.forces.hints;
    this.settings = settings;
    this.quarters = versus_quarters(screen, values.scene, settings);
    // The faces are over everything else.
    this.fronts = versus_quarters(screen, values.scene, settings);
    this.panels = this.quarters.map(|quarter| ());
    this.signs = this.quarters.map(|quarter| ());
    this.hints = this.quarters.map(|quarter| ());
    this.faces = this.quarters.map(|quarter| []);
    this.random = screen.translate(screen.definitions("tables").random_name.rows[0].text);
    this.tick = 0;
}

// Makes the quarter of a place again, for a player who has joined or for one who can.
fn quarter_opens(screen, place, kind) {
    let values = screen.values;
    let tables = screen.definitions("tables");
    let layer = this.quarters[place];
    layer.clear();
    let quarter = #{
        layer: layer,
        scene: values.scene,
        texts: this.settings.texts,
        kind: kind,
        side: 0,
        random: this.random,
    };
    let settings = this.settings;
    if place == 0 {
        // The first player has already chosen.
        settings.arrows.doings = [];
    }
    this.panels[place] = new_versus_panel(quarter, settings, tables);
    let signs = values.signs;
    this.signs[place] = put_plain(layer.held(signs.hold), values.scene, signs.first + this.numbers[place], signs.place);
    this.hints[place] = ();
    this.fronts[place].clear();
    this.faces[place] = [];
    if kind == "closed" {
        let joining = values.joining;
        let hint = tables.versus_hints.rows[joining.hint];
        hint.place = [joining.place[0], joining.place[1], hint.place[2]];
        let hints = this.settings.hints;
        hints.pages = joining.pages;
        this.hints[place] = new_menu_hint(layer, values.scene, hint, hints);
    }
}

// Shares the screen among those who hold a controller: two halves for two players, or for one who waits for another.
fn quarters_share(screen) {
    let others = [];
    for place in 1..this.ports.len() {
        if this.ports[place].is_there {
            others.push(place);
        }
    }
    let halves = screen.values.halves;
    let parts = if screen.spread[1] > screen.spread[0] { halves.over } else { halves.beside };
    let is_halved = others.len() < parts.len();
    let second = if others.is_empty() { 1 } else { others[0] };
    for place in 0..this.quarters.len() {
        for layer in [this.quarters[place], this.fronts[place]] {
            layer.visible = !is_halved || place == 0 || place == second;
            layer.is_alone = is_halved;
            layer.part = if is_halved {
                parts[if place == 0 { 0 } else { 1 }]
            } else {
                this.settings.quarters[place] + this.settings.quarter
            };
        }
    }
}

// Moves the quarters by one tick. `energy` is what a force can cost.
fn quarters_draw(screen, energy) {
    this.quarters_share(screen);
    let borgs = screen.definitions("borgs");
    let joining = screen.values.joining;
    let hints = this.settings.hints;
    hints.pages = joining.pages;
    this.tick += 1;
    let is_second = this.tick / hints.ticks % 2 == 1;
    for place in 0..this.panels.len() {
        let is_there = this.ports[place].is_there;
        this.signs[place].visible = is_there;
        let choice = this.choices[place];
        if choice.state == "away" {
            let active = #{};
            for page in joining.pages {
                active[page] = is_there && page == joining.page;
            }
            this.hints[place].hint_draw(active, hints, is_second);
            for actor in this.hints[place].actors {
                actor.visible = is_there;
            }
        } else {
            let shown = [choice.file, choice.force];
            if this.panels[place].shown != shown {
                this.panels[place].shown = shown;
                this.panels[place].panel_shows(borgs, this.coop_chosen(place), this.coop_paid(screen, place), energy);
                this.face_opens(screen, place);
            }
            this.face_draw(screen.values.faces, place, choice.there.force);
            if choice.there.members && this.panels[place].rows.is_empty() {
                this.panels[place].members_open(choice.row);
            }
        }
        this.panels[place].panel_draw(screen, choice, 0, 0);
    }
}

// Shows the face of the character a player is, if any.
fn face_opens(screen, place) {
    let settings = screen.values.faces;
    this.fronts[place].clear();
    this.faces[place] = [];
    let character = this.coop_character(place);
    if character == () {
        return;
    }
    let panel = campaign_values(screen).panel;
    let layer = this.fronts[place].held(settings.hold);
    let at = settings.place;
    let shadow = put_plain(layer, settings.scene, panel.faces.bubble, [at[0], at[1] + panel.faces.shadow, at[2] - 2.0]);
    let bubble = put_plain(layer, settings.scene, panel.faces.bubble, [at[0], at[1], at[2] - 1.0]);
    let face = put_plain(layer, settings.scene, panel.commanders[character], at);
    shadow.turn_z = settings.turn;
    bubble.turn_z = settings.turn;
    shadow.paint(0.0, 0.0, 0.0);
    this.faces[place] = [shadow, bubble, face];
    for part in this.faces[place] {
        part.opacity = 0.0;
    }
}

fn face_draw(settings, place, is_there) {
    for part in this.faces[place] {
        part.opacity = step_to(part.opacity, if is_there { 1.0 } else { 0.0 }, settings.fading);
    }
}
