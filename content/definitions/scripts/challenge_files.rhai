// What the challenge shows while a player loads a file: the number of the file and its box.
// In the functions that change them, `this` is one of them.

// The number opens with the movement of its pieces, the first one being a word.
fn new_challenge_number(layer, scene, row, settings) {
    let number = #{ settings: settings, actors: [], frame: 0 };
    for piece in row.pieces {
        let actor = put_straight(layer, scene, piece, row.place);
        actor.play(0);
        actor.speed = 0.0;
        number.actors.push(actor);
    }
    number
}

// The number is the one of the player, whose picture is turned away when nobody else plays.
fn number_draw(is_active, joined, is_pair) {
    if this.frame == 0 {
        for actor in this.actors {
            actor.look = max(joined - 1, 0);
        }
    }
    this.frame = if is_active { min(this.frame + 1, this.settings.open) } else { 0 };
    for (actor, index) in this.actors {
        actor.frame = this.frame;
        actor.visible = this.frame > 0;
        actor.turn_y = if index > 0 && !is_pair { this.settings.away } else { 0.0 };
    }
}

fn new_challenge_box(layer, scene, rows, settings) {
    let box = new_parts(layer, scene, settings.places.start);
    let floor = box.parts_put(rows[0].piece, rows[0].place);
    floor.size = rows[0].size;
    floor.turn_x = settings.floor.turn;
    floor.look = settings.floor.look;
    let figure = box.parts_put(rows[1].piece, rows[1].place);
    figure.size = rows[1].size;
    figure.play(0);
    figure.speed = 0.0;
    box.figure = figure;
    box.settings = settings;
    box.moment = 0.0;
    box
}

// It comes from one side while the player loads a file, and leaves by the other one once the file is loaded.
fn box_draw(page, joined) {
    let settings = this.settings;
    let places = settings.places;
    if page.is_there {
        this.parts_slide(places.stay, settings.share);
    } else if page.is_accepted {
        this.parts_slide(this.place_outside(places.leave, places.stay), settings.share);
    } else {
        this.parts_move(this.place_outside(places.start, places.stay));
    }
    this.moment += settings.lights.step;
    if this.moment >= settings.lights.count {
        this.moment -= settings.lights.count;
    }
    this.figure.frame = this.moment.to_int();
    this.figure.turn_y -= settings.turn;
    if joined > 0 {
        this.figure.look = joined - 1;
    }
}
