// Parts that are moved, shown and faded together.
// In the functions that change it, `this` is the whole of them, which has a `place`.

fn new_parts(layer, scene, place) {
    #{ layer: layer, scene: scene, place: place, parts: [], opacity: 0.0 }
}

// Adds an actor or a text, whose place is counted from the one of the whole.
fn parts_add(actor, offset) {
    this.parts.push(#{ actor: actor, offset: offset });
    actor.stand_at(sum_places(this.place, offset));
    actor
}

// Adds a piece of the scene of the whole, without the turn and the size it has there.
fn parts_put(piece, offset) {
    this.parts_add(put_plain(this.layer, this.scene, piece, offset), offset)
}

// Adds the digits of a number side by side around a place, on a line that leans.
fn parts_write(looks, digit, lean) {
    let turn = lean.to_radians();
    let actors = [];
    for (look, place) in looks {
        let along = digit.place[0] + digit.step * (2 * place + 1 - looks.len()) / 2.0;
        let offset = [
            along * turn.cos() - digit.place[1] * turn.sin(),
            along * turn.sin() + digit.place[1] * turn.cos(),
            digit.place[2],
        ];
        let actor = this.parts_put(digit.piece, offset);
        actor.turn_z = lean;
        actor.look = look;
        actors.push(actor);
    }
    actors
}

// Removes what was added from a position on.
fn parts_cut(from) {
    for part in this.parts.extract(from) {
        this.layer.remove(part.actor);
    }
    this.parts.truncate(from);
}

fn parts_move(place) {
    this.place = place;
    for part in this.parts {
        part.actor.stand_at(sum_places(place, part.offset));
    }
}

// Goes a share of the way to a place.
fn parts_slide(target, share) {
    let place = this.place;
    let way = [target[0] - place[0], target[1] - place[1], target[2] - place[2]];
    if way != [0.0, 0.0, 0.0] {
        this.parts_move([place[0] + way[0] * share, place[1] + way[1] * share, place[2] + way[2] * share]);
    }
}

// Appears at once and goes to where it stays, or fades then waits where it starts.
fn parts_visit(is_there, places, share, fading) {
    if is_there {
        this.opacity = 1.0;
        this.parts_slide(places.stay, share);
    } else if this.opacity <= 0.0 {
        this.parts_move(this.place_outside(places.start, places.stay));
    } else {
        this.opacity = max(this.opacity - fading, 0.0);
        this.parts_slide(places.stay, share);
    }
    this.parts_show(this.opacity > 0.0);
    this.parts_fade(this.opacity);
}

// Where the parts wait outside a picture of any shape, from their place outside the original one and the one they go to.
// That is far enough for the parts that go with the other side of the picture.
fn place_outside(place, stay) {
    let far = this.layer.spread.map(|spread| 2.0 * spread - 1.0);
    [stay[0] + (place[0] - stay[0]) * far[0], stay[1] + (place[1] - stay[1]) * far[1], place[2]]
}

fn parts_show(is_shown) {
    for part in this.parts {
        part.actor.visible = is_shown;
    }
}

fn parts_fade(opacity) {
    for part in this.parts {
        part.actor.opacity = opacity;
    }
}

// Puts an actor or a text at a place.
fn stand_at(place) {
    this.x = place[0];
    this.y = place[1];
    this.z = place[2];
}
