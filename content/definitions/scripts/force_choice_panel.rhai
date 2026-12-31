// The panel that shows the forces of a player one after the other, for the player to choose one.
// In the functions that change it, `this` is the panel.

// Makes the panel on a layer whose scene is `scene` and whose letters are `texts`, with some settings.
// Each force has the `number` it is known by, its `name`, its `units`, its `cost` and how many slots are `paid`.
fn new_force_panel(layer, scene, texts, look, settings, forces) {
    let places = settings.places;
    let panel = #{
        layer: layer,
        scene: scene,
        settings: settings,
        forces: forces,
        chosen: 0,
        tick: 0,
        // Ticks since the player can choose, or since the choice.
        arrow_tick: 0,
        state: "waiting",
    };
    panel.back = layer.fitted("covering").actor(scene, settings.back.piece);
    panel.back.play(0);
    panel.back.speed = 0.0;
    panel.back.look = settings.back.look;
    panel.title = put_straight(layer, scene, settings.title.piece, settings.title.place);
    panel.add_force_hints(settings.hints);
    panel.label = new_force_label(layer.held(places.holds.label), scene, texts, look, places.label);
    panel.price = new_force_price(layer.held(places.holds.price), scene, look, places.price);
    panel.disk = new_force_disk(layer, scene, look, places.disk);
    panel.arrows = put_straight(layer, scene, settings.arrows.piece, settings.arrows.place);
    panel.arrows.visible = false;
    panel
}

// What the buttons do, their pictures being smaller than in the scene.
fn add_force_hints(settings) {
    this.hints = [];
    let layer = this.layer.held(settings.hold);
    for hint in settings.kinds {
        for (piece, index) in hint.pieces {
            let part = settings.parts[index];
            let actor = put_straight(layer, this.scene, piece, [hint.x, settings.place[0], settings.place[1]]);
            actor.width = part.size;
            actor.height = part.size;
            this.hints.push(#{ actor: actor, piece: piece, x: hint.x, shift: part.x, blinks: index == settings.blinking });
        }
    }
}

// The force that is shown, or nothing when the player has none.
fn force_panel_chosen() {
    if this.chosen < this.forces.len() {
        this.forces[this.chosen]
    }
}

// Shows a force by its position among those that can be chosen.
fn force_panel_show(borgs, position) {
    this.chosen = position;
    let force = this.force_panel_chosen();
    if force == () {
        this.label.label_shows(0, "");
        this.price.price_shows(0);
        this.disk.disk_shows(borgs, [], 0);
    } else {
        this.label.label_shows(force.number, force.name);
        this.price.price_shows(force.cost);
        this.disk.disk_shows(borgs, force.units, force.paid);
    }
}

// Goes to another force with the controller of the player, and tells whether it has.
fn force_panel_move(borgs, pad) {
    let count = this.forces.len();
    if count < 2 {
        return false;
    }
    let repeat = this.settings.repeat;
    let step = if pad.repeated("left", repeat.delay, repeat.interval) {
        count - 1
    } else if pad.repeated("right", repeat.delay, repeat.interval) {
        1
    } else {
        return false;
    };
    this.force_panel_show(borgs, (this.chosen + step) % count);
    true
}

// Changes what the arrows tell: nothing while the player waits, that there is a choice, or that it is made.
fn force_panel_becomes(state) {
    this.state = state;
}

// Moves the background, the title, the buttons and the arrows.
fn force_panel_draw() {
    let settings = this.settings;
    this.tick += 1;
    this.back.frame = this.tick % settings.back.ticks;
    let title = settings.title;
    let wave = (360.0 * this.tick / title.ticks).to_radians().cos();
    let move_by = if this.tick < title.arriving { title.first } else { title.next };
    this.title.width = 1.0 + move_by[0] * wave;
    this.title.height = 1.0 + move_by[1] * wave;
    let is_second = this.tick / settings.hints.ticks % 2 == 1;
    let across = this.layer.spread[0];
    for hint in this.hints {
        hint.actor.piece = hint.piece + if is_second && hint.blinks { 1 } else { 0 };
        hint.actor.x = hint.x * across + hint.shift;
    }
    let is_blinking = this.state != "waiting" && this.forces.len() > 1;
    this.arrows.visible = is_blinking && this.arrow_tick / settings.arrows.ticks[this.state] % 2 == 0;
    this.arrow_tick = if is_blinking { this.arrow_tick + 1 } else { 0 };
}
