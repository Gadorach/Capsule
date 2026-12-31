// Strips around the map of the campaign: the name of the place, the energy and the buttons.
// In the functions that change it, `this` is the strips.

fn new_campaign_strips(settings, layer) {
    let strips = #{
        settings: settings,
        layer: layer,
        name: #{ value: (), state: "away", tick: 0, actors: [], is_wanted: false },
        energy: #{ shown: (), from: 0, state: "still", tick: 0, digits: [] },
        buttons: #{ actors: [], page: (), wanted: (), state: "away", tick: 0, count: 0 },
    };
    for part in settings.name.parts {
        let actor = put(layer.held(settings.name.hold), settings.scene, part.piece, part.place);
        actor.visible = false;
        strips.name.actors.push(actor);
    }
    strips.name.written = new_written_name(layer, settings.name.written);
    let layer = layer.held(settings.energy.hold);
    strips.energy.gear = put(layer, settings.scene, settings.energy.gear.piece, settings.energy.gear.place);
    put(layer, settings.scene, settings.energy.label.piece, settings.energy.label.place);
    for digit in 0..settings.energy.digits {
        strips.energy.digits.push(put(layer, settings.scene, settings.energy.digit.piece, settings.energy.digit.place));
    }
    strips
}

// Shows the level of difficulty of a campaign that has been finished once.
fn strips_show_level(level) {
    let settings = this.settings.level;
    let layer = this.layer.held(settings.hold);
    for part in settings.parts {
        put(layer, this.settings.scene, part.piece, part.place);
    }
    let digit = put(layer, this.settings.scene, settings.digit.piece, settings.digit.place);
    digit.look = min(level + 1, settings.last);
}

// `calls` tells whether the button of the garage calls the player.
fn strips_update(name, energy, page, builds_force, calls) {
    this.strips_update_name(name);
    this.strips_update_energy(energy);
    this.buttons.wanted = page;
    this.strips_update_buttons(builds_force, calls);
}

// The name comes back when it changes, and nothing hides it.
fn strips_update_name(name) {
    let settings = this.settings.name;
    if this.name.state == "away" || this.name.state == "there" && name != () && this.name.value != name {
        if name == () {
            return;
        }
        this.name.value = name;
        this.name.slide_start("arriving");
        if type_of(name) == "string" {
            this.name.written.name_write(name.to_upper());
        } else {
            this.name.written.name_write("");
            this.name.actors[settings.word].look = name;
        }
    } else if this.name.state == "there" && name == () {
        this.name.slide_start("leaving");
    }
    let share = this.name.slide_step(settings.ticks);
    for part in 0..this.name.actors.len() {
        this.name.actors[part].visible = share != ();
        if share != () {
            this.name.actors[part].x = settings.parts[part].place[0] + settings.far * share;
        }
    }
    if this.name.written.text != "" {
        this.name.written.name_replace(this.name.actors[settings.word]);
    }
}

// The energy counts up to what it is, and blinks for a while.
fn strips_update_energy(energy) {
    let settings = this.settings.energy;
    this.energy.gear.turn_z += settings.turn;
    if this.energy.shown == () {
        this.energy.shown = energy;
    }
    switch this.energy.state {
        "still" => {
            if this.energy.shown != energy {
                this.energy.state = "counting";
                this.energy.from = this.energy.shown;
                this.energy.tick = 0;
            }
        }
        "counting" => {
            this.energy.tick += 1;
            this.energy.shown = this.energy.from + (energy - this.energy.from) * this.energy.tick / settings.ticks;
            if this.energy.tick >= settings.ticks {
                this.energy.shown = energy;
                this.energy.state = "counted";
            }
        }
        "counted" => {
            this.energy.tick += 1;
            if this.energy.tick > settings.blinks_until {
                this.energy.state = "still";
                this.energy.tick = 0;
            }
        }
    }
    let digits = this.energy.shown.to_string();
    let is_lit = (this.energy.tick / settings.blink) % 2 == 1;
    for position in 0..this.energy.digits.len() {
        let digit = this.energy.digits[position];
        digit.visible = position < digits.len();
        if digit.visible {
            let value = parse_int(digits.sub_string(position, 1));
            digit.look = if is_lit { value + settings.lit } else { value };
            digit.x = settings.digit.place[0] + (position - (digits.len() - 1) / 2.0) * settings.spacing;
        }
    }
}

// The buttons go down and come back when their page changes.
fn strips_update_buttons(builds_force, calls) {
    let settings = this.settings.buttons;
    this.buttons.count += 1;
    if this.buttons.state == "away" {
        if this.buttons.wanted == () {
            return;
        }
        this.buttons.page = this.buttons.wanted;
        this.strips_put_buttons(builds_force);
        this.buttons.slide_start("arriving");
    } else if this.buttons.state == "there" && this.buttons.page != this.buttons.wanted {
        this.buttons.slide_start("leaving");
    }
    let share = this.buttons.slide_step(settings.ticks);
    if share == () {
        for button in this.buttons.actors {
            this.layer.remove(button.actor);
        }
        this.buttons.actors = [];
        return;
    }
    let is_down = (this.buttons.count / settings.blink) % 2 == 1;
    let is_lit = calls && (this.buttons.count / settings.calling) % 2 == 1;
    for button in this.buttons.actors {
        button.actor.y = button.y - settings.far * share;
        if button.blinks {
            button.actor.piece = if is_down { button.piece + 1 } else { button.piece };
        }
        if button.calls {
            button.actor.frame = if is_lit { 1 } else { 0 };
        }
    }
}

fn strips_put_buttons(builds_force) {
    let settings = this.settings.buttons;
    let page = settings.pages[this.buttons.page];
    let columns = if builds_force { page.with_force } else { page.without_force };
    for button in columns {
        let model = settings.models[button.model];
        let actor = put(this.layer.held(settings.hold), this.settings.scene, model.piece, [button.x, model.place[0], model.place[1]]);
        if model.calls {
            actor.play(0);
            actor.speed = 0;
        }
        let shown = #{ actor: actor, y: model.place[0], piece: model.piece, blinks: model.blinks, calls: model.calls };
        this.buttons.actors.push(shown);
    }
}
