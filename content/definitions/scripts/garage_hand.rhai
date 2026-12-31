// The hand, what it carries and what it shows.
// In these functions, `this` is the garage.

fn hand_open(screen) {
    let settings = screen.values.hand;
    let balloon = screen.values.balloon;
    this.hand_x = settings.place[0];
    this.hand_z = settings.place[1];
    // The hand gets the size of the ring over it.
    this.hand_size = 1.0;
    this.hand_layer = this.desk_near_layer(screen);
    // What is right in front of the camera.
    this.front_layer = desk_layer(screen);
    this.hand = put_straight(this.hand_layer, "deck", settings.free, [0.0, 0.0, 0.0]);
    this.held_icon = ();
    this.held_borg = ();
    this.hand_tick = 0;
    // The cell, the slot and the borg under the hand.
    this.cell = -1;
    this.slot = -1;
    this.hovered = 0;
    this.is_over_ring = false;
    this.balloon = #{ ticks: 0, number: 0, parts: [], lengths: [0, 0] };
    let around = this.front_layer.held(balloon.hold);
    this.balloon.parts.push(put_straight(around, "deck", balloon.piece, [0.0, 0.0, 0.0]));
    this.balloon.name = around.write("messages", "");
    this.balloon.name.stance = "upright";
    this.balloon.name.x = balloon.name.place[0];
    this.balloon.name.y = balloon.name.place[1];
    this.balloon.name.z = balloon.name.place[2];
    this.balloon.name.size = balloon.name.size;
    this.balloon.name.advance = balloon.name.advance;
    this.balloon.name.colour = balloon.name.colour;
    this.balloon.numbers = [];
    for place in balloon.numbers {
        let digits = [];
        for index in 0..balloon.digit.count {
            let digit = put_straight(around, "deck", balloon.digit.piece, [0.0, 0.0, 0.0]);
            digit.width = balloon.digit.size;
            digit.height = balloon.digit.size;
            digits.push(digit);
        }
        this.balloon.numbers.push(digits);
    }
}

// Puts the hand over a cell of the box, near the middle of the picture.
fn hand_go_to(screen, cell) {
    let settings = screen.values.hand;
    let box = screen.values.box;
    let place = box_place(box, cell, [box.cell / 2.0, box.cell / 2.0]);
    let shown_from = this.desk_across(screen, box.corner[0] + settings.shown_from) - box.corner[0];
    this.box_x = min(max(shown_from - place[0], this.box_end(screen)), settings.left.box);
    this.box_z = min(max(settings.shown_from - place[2], this.box_near(settings)), settings.back.box);
    this.hand_x = box.corner[0] + place[0] + this.box_x;
    this.hand_z = box.corner[1] + place[2] + this.box_z;
}

// Moves the hand with the stick, the box under it, and tells what it is over.
fn hand_move(screen) {
    let settings = screen.values.hand;
    let last_room = this.desk_room(this.hand_z);
    this.hand_x += screen.stick_x * settings.speed;
    this.hand_z -= screen.stick_y * settings.speed;
    let near = this.hand_near(screen);
    this.hand_push("hand_z", "box_z", near, near, this.box_near(settings), settings.push, 1);
    this.hand_push("hand_z", "box_z", settings.back.hand, settings.back.hand, settings.back.box, settings.push, -1);
    let room = this.desk_room(this.hand_z);
    let right = this.desk_across(screen, settings.right.hand) + room;
    let edge = if this.hides_ring { this.desk_across(screen, settings.right.hand_without_ring) + room } else { right };
    // The side of a wide picture is further for a hand that is far, which follows it without moving the box.
    this.hand_x -= max(min(this.hand_x - right, last_room - room), 0.0);
    let left = this.desk_across(screen, settings.left.hand);
    this.hand_push("hand_x", "box_x", edge, right, this.box_end(screen), settings.push, 1);
    this.hand_push("hand_x", "box_x", left, settings.left.hand_at_end, settings.left.box, settings.push, -1);
    this.hand_find(screen);
}

// Farthest the box goes to the left, where its last cells are next to the ring.
fn box_end(screen) {
    let hand = screen.values.hand;
    let box = screen.values.box;
    let side = box.corner[0] + box.cell * box.columns * box.groups;
    min(this.desk_across(screen, side + hand.right.box) - side + this.room, hand.left.box)
}

// Farthest the box goes from the camera, which sees it whole when it is near.
fn box_near(settings) {
    if this.sight.is_near { settings.back.box } else { settings.near.box }
}

// Nearest the hand comes: over the last cells, or over the last slots of the ring.
fn hand_near(screen) {
    let hand = screen.values.hand;
    if !this.sight.is_near {
        return hand.near.hand;
    }
    let over = this.sight.sight_goes_to(this.view, this.ring_sight, [this.hand_x, this.hand_z]);
    if this.hides_ring || abs(over[0] - this.slot_places.middle[0]) > screen.values.ring.reach {
        return hand.near.hand + hand.back.box - hand.near.box;
    }
    this.ring_sight.sight_goes_to(this.view, this.sight, [over[0], hand.near.hand])[1]
}

// Moves the box instead of the hand when the hand is over an edge, until the end of the box.
// `way` is 1 for the edges that stop the hand when it goes up, and -1 for the others.
fn hand_push(hand, box, edge, last_edge, end, most, way) {
    let over = (this[hand] - edge) * way;
    if over <= 0.0 {
        return;
    }
    let step = min(over, most) * way;
    this[box] -= step;
    this[hand] -= step;
    if (this[box] - end) * way < 0.0 {
        this[hand] -= this[box] - end;
        this[box] = end;
        if (this[hand] - last_edge) * way > 0.0 {
            this[hand] = last_edge;
        }
    }
}

// The slot or the cell under the hand, and its borg.
fn hand_find(screen) {
    let ring = screen.values.ring;
    let box = screen.values.box;
    this.hovered = 0;
    this.slot = -1;
    this.cell = -1;
    let over = this.sight.sight_goes_to(this.view, this.ring_sight, [this.hand_x, this.hand_z]);
    this.is_over_ring = distance(over[0], over[1], this.slot_places.middle) <= ring.reach;
    if this.is_over_ring {
        if this.ring_turning == 0 && this.ring_moving == 0 {
            for (place, slot) in this.slot_places.slots {
                if place[0] <= ring.right && distance(over[0], over[1], place) <= ring.slot_reach {
                    this.slot = slot;
                    break;
                }
            }
        }
        if this.slot >= 0 {
            this.hovered = this.forces[this.force].slots[this.slot];
        }
        return;
    }
    let column = floor((this.hand_x - this.box_x - box.corner[0]) / box.cell).to_int();
    let row = floor((this.hand_z - this.box_z - box.corner[1]) / box.cell).to_int();
    if column >= 0 && column < box.groups * box.columns && row >= 0 && row < box.rows {
        this.cell = column / box.columns * box.columns * box.rows + column % box.columns + row * box.columns;
        this.hovered = this.cells[this.cell];
    }
}

fn distance(x, z, place) {
    let across = x - place[0];
    let along = z - place[1];
    sqrt(across * across + along * along)
}

// Where something is drawn at a height over the place of the hand.
// The camera sees what is high further from its middle, which a wide picture counts as the original does from side to side.
fn hand_across(settings, height) {
    let eye = this.sight.eye;
    let first = settings.left.hand_at_end;
    let last = settings.right.hand;
    let share = (this.hand_x - first) / (last - first + this.desk_room(this.hand_z));
    let seen = first + share * (last - first) + this.sight.shift - eye[0];
    let scale = eye[1] / (eye[1] - height);
    eye[0] + (this.hand_x - eye[0] + seen * (scale - 1.0)) / scale
}

fn hand_draw(screen) {
    let settings = screen.values.hand;
    this.hand_tick += 1;
    let is_carrying = this.carried > 0;
    let size = if this.is_over_ring { 1.0 / this.sight.zoom } else { 1.0 };
    this.hand_size = approach(this.hand_size, size, settings.shrinking);
    let height = (settings.height + if is_carrying { settings.carrying_height } else { 0.0 }) * this.hand_size;
    this.hand.piece = if is_carrying { settings.carrying } else { settings.free };
    this.hand.look = sin((settings.pulse * this.hand_tick).to_radians()) / 2.0 + 0.5;
    this.hand.size = this.hand_size;
    this.hand.place(this.hand_across(settings, height), height, this.hand_z);
    this.hand_draw_icon(screen, settings.icon, height);
    this.balloon_draw(screen);
}

// Shows the borg the hand carries.
fn hand_draw_icon(screen, settings, height) {
    let unit = this.garage_unit(this.carried);
    let borg = if unit != () { unit.borg };
    if this.held_borg != borg {
        if this.held_icon != () {
            this.hand_layer.remove(this.held_icon);
            this.held_icon = ();
        }
        let borgs = screen.definitions("borgs");
        if borg != () && "icon" in borgs[borg] {
            this.held_icon = this.hand_layer.picture(borgs[borg].icon);
        }
        this.held_borg = borg;
    }
    if this.held_icon != () {
        // The icon hangs under the hand, and leans to the camera as the hand is seen from there.
        this.held_icon.size = settings.size * this.hand_size;
        let eye = this.sight.eye;
        let towards = [eye[1] - height, eye[2] - this.hand_z];
        let lean = atan(-towards[0], towards[1]);
        let drop = settings.drop * this.hand_size;
        this.held_icon.turn_x = lean.to_degrees();
        let low = height - drop * cos(lean);
        this.held_icon.place(this.hand_across(screen.values.hand, low), low, this.hand_z - drop * sin(lean));
    }
}

// Shows what the borg under the hand is, or the one it carries.
fn balloon_draw(screen) {
    let settings = screen.values.balloon;
    let number = if this.carried > 0 { this.carried } else { this.hovered };
    if this.carried == 0 && this.cell >= 0 && this.garage_is_in_force(number) {
        number = 0;
    }
    let unit = this.garage_unit(number);
    if unit != () {
        this.balloon.ticks = settings.ticks;
        if number != this.balloon.number {
            this.balloon_fill(screen, settings, unit);
        }
        this.balloon.number = number;
        let side = if this.hand_x > this.desk_across(screen, settings.right_from) + this.room / 2.0 { 1 } else { 0 };
        let row = if this.hand_z < settings.far_from { 1 } else { 0 };
        this.balloon_place(settings, settings.places[side][row]);
    } else if this.balloon.ticks > 0 {
        this.balloon.ticks -= 1;
        if this.balloon.ticks == 0 {
            this.balloon.number = 0;
        }
    }
    let is_shown = this.balloon.ticks > 0;
    for part in this.balloon.parts {
        part.visible = is_shown;
    }
    this.balloon.name.visible = is_shown;
    for (digits, line) in this.balloon.numbers {
        for (digit, place) in digits {
            digit.visible = is_shown && place < this.balloon.lengths[line];
        }
    }
}

fn balloon_fill(screen, settings, unit) {
    let borg = screen.definitions("borgs")[unit.borg];
    this.balloon.name.write(screen.translate(borg.name));
    let numbers = [borg.energy_cost[unit.colour], unit.level + 1];
    this.balloon.lengths = numbers.map(|number| if number < 0 { 0 } else { number.to_string().len() });
    for (number, line) in numbers {
        show_number(this.balloon.numbers[line], number);
    }
    if this.balloon.parts.len() > 1 {
        this.front_layer.remove(this.balloon.parts.pop());
    }
    if unit.colour in settings.colours {
        this.balloon.parts.push(put_straight(this.front_layer.held(settings.hold), "deck", settings.colours[unit.colour], [0.0, 0.0, 0.0]));
    }
}

fn balloon_place(settings, place) {
    this.view.place_before(this.balloon.parts[0], place, [0.0, 0.0, 0.0]);
    if this.balloon.parts.len() > 1 {
        this.view.place_before(this.balloon.parts[1], place, settings.colour_place);
    }
    this.balloon.name.follow(this.balloon.parts[0]);
    for (digits, line) in this.balloon.numbers {
        let first = settings.numbers[line];
        for (digit, index) in digits {
            this.view.place_before(digit, place, [first[0] + settings.digit.step * index, first[1], first[2]]);
        }
    }
}
