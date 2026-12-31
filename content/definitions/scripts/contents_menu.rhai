// What the player chooses among the contents of a screen, each choice being shown by one of its pieces.
// In the functions that change it, `this` is the menu.

fn new_contents_menu(settings) {
    #{ settings: settings, chosen: (), time: 0 }
}

// The choices as the contents have them now, from the first one to the last one.
fn contents_choices(screen) {
    let contents = screen.contents;
    let choices = [];
    if !("choices" in contents) {
        return choices;
    }
    for name in contents.choices.keys() {
        let choice = contents.choices[name];
        if screen.has_piece(choice.piece) && !("is_hidden" in contents.pieces[choice.piece]) {
            choice.name = name;
            // What the contents do not say is as it is for any piece.
            choice.order = choice.get("order") ?? 0.0;
            choice.colour = contents.pieces[choice.piece].get("colour") ?? [1.0, 1.0, 1.0];
            choices.push(choice);
        }
    }
    choices.sort(|one, other| if one.order < other.order { -1 } else if one.order > other.order { 1 } else { 0 });
    choices
}

// The choice that has a name, or nothing.
fn contents_choice(choices, name) {
    let place = choices.index_of(|choice| choice.name == name);
    if place < 0 { () } else { choices[place] }
}

// The way each direction goes on the picture.
fn contents_way(direction) {
    switch direction {
        "up" => [0.0, 1.0],
        "down" => [0.0, -1.0],
        "left" => [-1.0, 0.0],
        _ => [1.0, 0.0],
    }
}

// How far a place is from another one in some way, what is aside counting more, or nothing when it is not that way.
fn contents_distance(from, to, way) {
    if !("x" in from) || !("x" in to) {
        return ();
    }
    let across = to.x - from.x;
    let up = to.y - from.y;
    let ahead = across * way[0] + up * way[1];
    let aside = abs(across * way[1]) + abs(up * way[0]);
    if ahead <= 1.0 || ahead < aside / 2.0 { () } else { ahead + aside * 2.0 }
}

// The nearest choice in some way from a place, with its distance, or nothing.
fn contents_nearest(screen, choices, from, way) {
    let nearest = ();
    for choice in choices {
        let distance = contents_distance(from, screen.seen_place(choice.piece), way);
        if distance != () && (nearest == () || distance < nearest.distance) {
            nearest = #{ choice: choice, distance: distance };
        }
    }
    nearest
}

// The farthest choice the other way, where the player comes back after the last one, or nothing.
fn contents_farthest(screen, choices, from, way) {
    let farthest = ();
    for choice in choices {
        let distance = contents_distance(from, screen.seen_place(choice.piece), [-way[0], -way[1]]);
        if distance != () && (farthest == () || distance > farthest.distance) {
            farthest = #{ choice: choice, distance: distance };
        }
    }
    farthest
}

// Goes to another choice when a player asks for it, and tells whether it does.
fn contents_move(screen, choices) {
    let chosen = contents_choice(choices, this.chosen);
    if chosen == () {
        this.chosen = if choices.len == 0 { () } else { choices[0].name };
        return false;
    }
    for direction in ["up", "down", "left", "right"] {
        if screen.repeated(direction) {
            let from = screen.seen_place(chosen.piece);
            let way = contents_way(direction);
            let next = contents_nearest(screen, choices, from, way);
            if next == () {
                next = contents_farthest(screen, choices, from, way);
            }
            if next != () {
                this.chosen = next.choice.name;
                this.time = 0;
                return true;
            }
        }
    }
    false
}

// Shows what comes and goes with each choice: what turns around it until the player is on it, then its label.
// `chosen` is the name of the choice the player is on, or nothing, and `is_there` whether the choices are.
fn contents_dress(screen, choices, chosen, is_there) {
    for choice in choices {
        let is_chosen = choice.name == chosen;
        if "ring" in choice && screen.has_piece(choice.ring) {
            let ring = screen.piece(choice.ring);
            ring.visible = is_there && !is_chosen;
        }
        if "label" in choice && screen.has_piece(choice.label) {
            let label = screen.piece(choice.label);
            label.visible = is_there && is_chosen;
        }
    }
}

// Puts the labels that are near what they name between it and the eye, for them to hide its middle wherever it is.
fn contents_near(screen, choices, eye) {
    for choice in choices {
        if !("label_near" in choice && "label" in choice && screen.has_piece(choice.label)) {
            continue;
        }
        let actor = screen.piece(choice.piece);
        let place = [actor.x, actor.y, actor.z];
        let way = [eye[0] - place[0], eye[1] - place[1], eye[2] - place[2]];
        let share = choice.label_near / sqrt(way[0] * way[0] + way[1] * way[1] + way[2] * way[2]);
        let label = screen.piece(choice.label);
        label.place(place[0] + way[0] * share, place[1] + way[1] * share, place[2] + way[2] * share);
        label.faces_camera = true;
    }
}

// Turns the choices that do, and what is around them.
fn contents_turn(screen, choices) {
    for choice in choices {
        let actor = screen.piece(choice.piece);
        actor.spin_y += choice.get("turn") ?? 0.0;
        if "ring" in choice && screen.has_piece(choice.ring) {
            let ring = screen.piece(choice.ring);
            ring.spin_y += choice.get("ring_turn") ?? 0.0;
        }
    }
}

// Shows the choice of the player by its label when it has one.
// Any other choice grows and shrinks when it is the one of the player, and is dimmer when it is not.
fn contents_show(screen, choices) {
    let settings = this.settings;
    this.time += 1;
    contents_turn(screen, choices);
    contents_dress(screen, choices, this.chosen, true);
    for choice in choices {
        if "label" in choice {
            continue;
        }
        let actor = screen.piece(choice.piece);
        let is_chosen = choice.name == this.chosen;
        let light = if is_chosen { 1.0 } else { settings.dim };
        actor.red = choice.colour[0] * light;
        actor.green = choice.colour[1] * light;
        actor.blue = choice.colour[2] * light;
        let swell = (1.0 - cos((this.time * settings.pulse).to_radians())) / 2.0;
        actor.zoom = if is_chosen { 1.0 + settings.growth * swell } else { 1.0 };
    }
}

// Goes where a goal leads: to another screen instead of this one or over it, back, or out of the game.
// A screen that came over nothing goes back to the first menu.
fn contents_go(screen, goal) {
    if goal == "quit" {
        screen.quit();
    } else if goal == "close" && screen.can_close {
        screen.close();
    } else if goal == "close" {
        screen.open(this.settings.home);
    } else if "visit" in goal {
        screen.visit(goal.visit.screen, contents_arguments(goal.visit));
    } else {
        screen.open(goal.open.screen, contents_arguments(goal.open));
    }
}

fn contents_arguments(goal) {
    if "arguments" in goal { goal.arguments } else { #{} }
}
