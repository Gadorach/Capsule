// Pieces of the scenes on a layer, their numbers and how they slide.

// Adds a piece of a scene at a place.
fn put(layer, scene, piece, place) {
    let actor = layer.actor(scene, piece);
    actor.place(place[0], place[1], place[2]);
    actor
}

// Adds what shows someone at a place: a piece of a scene, on which another picture goes when `picture` names one.
fn put_likeness(layer, likeness, place) {
    if !("picture" in likeness) {
        return put(layer, likeness.scene, likeness.piece, place);
    }
    let actor = layer.actor(likeness.scene, likeness.piece, likeness.picture);
    actor.place(place[0], place[1], place[2]);
    actor
}

// Gives a name the size of a look, or a smaller one when it is wider than the wide letters there is `room` for.
fn fit_name(text, look, room) {
    let scale = if text.width > room { room / text.width } else { 1.0 };
    text.size = look.size * scale;
    text.advance = look.advance * scale;
}

// Adds a piece of a scene at a place, without the turn it has in its scene.
fn put_straight(layer, scene, piece, place) {
    let actor = put(layer, scene, piece, place);
    actor.turn_x = 0.0;
    actor.turn_y = 0.0;
    actor.turn_z = 0.0;
    actor
}

// Adds a piece of a scene at a place, without the turn and the size it has in its scene.
fn put_plain(layer, scene, piece, place) {
    let actor = put_straight(layer, scene, piece, place);
    actor.size = 1.0;
    actor
}

// Adds a piece of the `scene` of some settings, `stretch` times wider than it is, as the view of a player is.
fn put_stretched(layer, settings, piece, place, size) {
    let actor = layer.actor(settings.scene, piece);
    actor.place(place[0] * settings.stretch, place[1], place[2]);
    actor.width = size[0] * settings.stretch;
    actor.height = size[1];
    actor
}

// How many lines a list has: more than `count` on a high picture. `sight` is how high the original picture is where the
// lines are, and `step` how far each one is from the one before it.
fn lines_seen(layer, count, sight, step) {
    count + (sight * (layer.spread[1] - 1.0) / step.abs()).floor().to_int()
}

// The first line of a list of `count` things that shows `lines` of them, near `first` and with the chosen one.
fn first_seen(first, chosen, count, lines) {
    max(min(min(first, chosen), count - lines), max(chosen - lines + 1, 0))
}

// What a piece that slides is held by: its own sides while it is there, `side` across the picture once it is outside.
fn slide_hold(hold, side, share) {
    [hold[0] + (side - hold[0]) * share, hold[1]]
}

// What goes with the middle of a part of the screen is held by.
fn part_hold(part) {
    [2.0 * part[0] + part[2] - 1.0, 1.0 - 2.0 * part[1] - part[3]]
}

// The next moment of what jumps once, then beats.
fn next_beat(beat, settings) {
    let next = beat + 1;
    if next >= settings.ticks * 2 { next - settings.ticks } else { next }
}

// Width and height at a moment of a beat, one of them growing while the other one shrinks.
fn beat_size(beat, settings) {
    let wave = (360.0 * beat / settings.ticks).to_radians().cos();
    let share = if beat < settings.arriving { settings.first } else { settings.next };
    [1.0 + share[0] * wave, 1.0 + share[1] * wave]
}

// Where a place of a picture of the original shape goes on one that shows `spread` times as much around a middle.
fn spread_place(place, middle, spread) {
    [middle[0] + (place[0] - middle[0]) * spread[0], middle[1] + (place[1] - middle[1]) * spread[1], place[2]]
}

// A place, moved as much as another one is far from the origin.
fn sum_places(place, other) {
    [place[0] + other[0], place[1] + other[1], place[2] + other[2]]
}

fn distance_squared(place, other) {
    (place[0] - other[0]) ** 2 + (place[1] - other[1]) ** 2 + (place[2] - other[2]) ** 2
}

// A place that goes to another one by a step at most.
fn step_towards(place, target, step) {
    let way = [target[0] - place[0], target[1] - place[1], target[2] - place[2]];
    let length = (way[0] ** 2 + way[1] ** 2 + way[2] ** 2).sqrt();
    if length <= step {
        return target;
    }
    let share = step / length;
    [place[0] + way[0] * share, place[1] + way[1] * share, place[2] + way[2] * share]
}

// A number that goes to another one by a step at most.
fn step_to(number, target, step) {
    if number < target { min(number + step, target) } else { max(number - step, target) }
}

// The figures of a number, from the first one to the last one. A minus is a zero.
fn figures(number, most) {
    min(number, most).to_string().to_chars().map(|figure| if figure == '-' { 0 } else { parse_int(figure.to_string()) })
}

// Shows a number with digits that go from the last one to the first one. One below 0 is not shown.
fn show_number(digits, number) {
    let written = if number < 0 { "" } else { number.to_string() };
    for place in 0..digits.len() {
        digits[place].visible = place < written.len();
        if place < written.len() {
            digits[place].look = parse_int(written.sub_string(written.len() - 1 - place, 1));
        }
    }
}

// Share of the way between its place and the outside where something that slides is, or nothing when it is gone.
fn slide_step(ticks) {
    switch this.state {
        "arriving" => {
            this.tick += 1;
            if this.tick > ticks {
                this.state = "there";
                return 0.0;
            }
            1.0 - eased(this.tick, ticks)
        }
        "there" => 0.0,
        "leaving" => {
            this.tick += 1;
            if this.tick > ticks {
                this.state = "away";
                return ();
            }
            eased(this.tick, ticks)
        }
        _ => (),
    }
}

fn slide_start(state) {
    this.state = state;
    this.tick = 0;
}
