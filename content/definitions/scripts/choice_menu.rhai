// A panel with choices one under the other, a bar and a gear being beside the one that is chosen.
// In the functions that change it, `this` is the menu.

// `choices` has the piece, the place and the height of the cursor of each choice, `choice` being chosen first.
fn new_choice_menu(screen, choices, choice) {
    let settings = screen.definitions("tables").choice_menu;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.sorted = true;
    let menu = #{
        settings: settings,
        layer: layer,
        choices: choices,
        choice: choice,
        age: 0,
        panel: still_piece(layer, settings.scene, settings.panel),
        bar: menu_piece(layer, settings.scene, settings.bar),
        gear: menu_piece(layer, settings.scene, settings.gear),
        labels: [],
    };
    for choice in choices {
        menu.labels.push(still_piece(layer, settings.scene, choice));
    }
    menu
}

fn menu_piece(layer, scene, part) {
    put(layer, scene, part.piece, part.place)
}

// A piece whose frames the script chooses.
fn still_piece(layer, scene, part) {
    let actor = menu_piece(layer, scene, part);
    actor.play(0);
    actor.speed = 0;
    actor
}

// Whether the player can choose.
fn choices_are_ready() {
    this.age >= this.settings.rest
}

// Goes to another choice when the player asks for it, and tells whether it did.
fn choices_move(screen) {
    let step = asked_step(screen);
    if step == 0 {
        return false;
    }
    let count = this.choices.len();
    this.choice = (this.choice + step + count) % count;
    screen.sound(this.settings.sounds.move);
    true
}

// Down goes to the next choice, up to the previous one.
fn asked_step(screen) {
    if screen.repeated("down") {
        1
    } else if screen.repeated("up") {
        -1
    } else {
        0
    }
}

// Goes on by a tick, `is_lit` telling whether the chosen label shines.
fn choices_show(is_lit) {
    let settings = this.settings;
    this.age += 1;
    let is_there = this.age >= settings.appearing;
    this.panel.frame = min(this.age - 1, settings.panel.opening);
    for (label, place) in this.labels {
        label.visible = is_there;
        label.frame = if place != this.choice {
            settings.looks.aside
        } else if is_lit {
            settings.looks.lit
        } else {
            settings.looks.chosen
        };
    }
    let height = this.choices[this.choice].cursor;
    this.bar.visible = is_there;
    this.bar.y = height;
    this.gear.visible = is_there;
    this.gear.y = height;
    this.gear.turn_z += settings.gear.turn;
}

// Whether something that was chosen some ticks ago shines.
fn choice_is_lit(ticks, blink) {
    ticks / blink % 2 == 1
}
