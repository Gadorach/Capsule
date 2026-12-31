// The room of the versus: what never moves, the lights of the places and the names over them.
// In the functions that change it, `this` is the room.

// Makes the room on a layer that is seen by the camera of its scene.
fn new_versus_room(layer, settings) {
    let scene = settings.scene;
    let room = #{
        layer: layer,
        settings: settings,
        // Moment of the movement of the camera.
        frame: 0,
        // The floor, then what goes on around it.
        floors: [put_plain(layer, scene, settings.floor.piece, settings.floor.place)],
        // What grows with the picture.
        stretched: [],
        // What is behind everything, then what the camera goes through.
        boards: [],
        doors: [],
        sign: put_plain(layer, scene, settings.sign.piece, settings.sign.place),
        beat: 0,
        lights: [],
        // Places that are lit, and ticks since they are.
        lit: [],
        pulse: 0,
        names: [],
        // Ticks since the sides are accepted.
        blink: 0,
    };
    for place in settings.beyond.places {
        let floor = put_plain(layer, scene, settings.beyond.piece, place);
        floor.leave_out(settings.beyond.left_out);
        room.floors.push(floor);
    }
    for part in settings.still {
        room.boards.push(room.room_part(part));
    }
    for part in settings.doors {
        room.doors.push(room.room_part(part));
    }
    for turn in settings.lights.turns {
        let light = put_plain(layer, scene, settings.lights.piece, settings.lights.place);
        light.turn_z = turn;
        let colour = settings.lights.colours[room.lights.len() % 2];
        light.paint(colour[0], colour[1], colour[2]);
        light.visible = false;
        room.lights.push(light);
    }
    for player in 0..4 {
        let name = put_plain(layer, scene, settings.names.computer, [0.0, 0.0, settings.names.depth]);
        name.visible = false;
        room.names.push(name);
    }
    room
}

// Adds a part of the board to the room.
fn room_part(part) {
    let actor = put_plain(this.layer, this.settings.scene, part.piece, part.place);
    if part.stretches {
        this.stretched.push(actor);
    }
    actor
}

// The floor goes on as far as the picture shows, and the board is as large as the picture once the camera is in front of it.
fn room_spread() {
    let spread = this.layer.spread;
    let settings = this.settings;
    let left_at = settings.over_floor.left_at;
    let gone = max(this.frame - left_at, 0) / (settings.through.from - left_at).to_float();
    let is_original = spread[0] <= 1.0 && spread[1] <= 1.0;
    // What is behind the board would hide the panels of the players once the camera goes through it.
    let is_beyond = !is_original && this.frame < settings.through.from;
    for (floor, index) in this.floors {
        floor.visible = index == 0 || is_beyond;
        floor.y = -settings.sinks * (spread[1] - 1.0) * min(gone, 1.0);
    }
    let widening = settings.widening;
    for part in this.stretched {
        part.widen(widening.rim, [widening.seen[0] * (spread[0] - 1.0), widening.seen[1] * (spread[1] - 1.0)]);
    }
}

// Moves the camera by one tick, and tells whether it is where it has to go.
fn room_goes_to(frame) {
    this.frame = step_to(this.frame, frame, 1);
    this.frame == frame
}

// What is left of the room, once the camera begins to go through it.
fn room_left() {
    let through = this.settings.through;
    min(max(1.0 - (this.frame - through.from) / through.ticks, 0.0), 1.0)
}

// Whether the camera has gone through the room.
fn room_is_gone() {
    let through = this.settings.through;
    this.frame >= through.from + through.ticks
}

// The moment of the camera at a moment of the room.
// In a picture higher than the original one, it stays over the floor until it goes to the table, as it would see the horizon.
fn room_camera(frame) {
    let over = this.settings.over_floor;
    if this.layer.spread[1] <= 1.0 || frame <= over.frame {
        return frame;
    }
    if frame <= over.left_at {
        return over.frame;
    }
    let last = this.settings.through.from;
    over.frame + (last - over.frame) * (frame - over.left_at) / (last - over.left_at).to_float()
}

// How much of the board is there: a picture higher than the original one would see it behind the floor.
fn room_board() {
    if this.layer.spread[1] <= 1.0 {
        return 1.0;
    }
    let over = this.settings.over_floor;
    min(max(this.frame - over.left_at, 0) / over.appearing.to_float(), 1.0)
}

// Moves everything by one tick. Each player has a `place`, where it goes to, and a `kind`: joined, computer or closed.
fn room_draw(players, is_accepted) {
    let settings = this.settings;
    let through = settings.through;
    this.layer.camera_frame = this.room_camera(min(this.frame, through.from));
    let passed = max(this.frame - through.from, 0) / through.ticks;
    this.layer.camera_shift = through.shift.map(|far| far * min(passed, 1.0));
    let board = this.room_board();
    for part in this.boards {
        part.visible = board > 0.0;
        part.opacity = board;
    }
    let left = this.room_left() * board;
    let is_there = board > 0.0 && !this.room_is_gone();
    this.room_spread();
    for door in this.doors {
        door.visible = is_there;
        door.opacity = left;
    }
    this.sign.visible = is_there;
    this.sign.opacity = left;
    this.beat = if this.frame < settings.sign.from { 0 } else { next_beat(this.beat, settings.sign) };
    let size = beat_size(this.beat, settings.sign);
    this.sign.width = size[0];
    this.sign.height = size[1];
    this.room_light(players, is_accepted, is_there);
    this.room_name(players, is_accepted, is_there);
}

// The lights grow under the places the players are on, again and again until the sides are accepted.
fn room_light(players, is_accepted, is_there) {
    let settings = this.settings.lights;
    this.pulse += 1;
    if this.pulse > settings.ticks {
        if is_accepted {
            this.pulse = settings.ticks + 1;
        } else {
            this.pulse = 0;
            this.lit = players.filter(|player| player.kind == "joined").map(|player| player.over);
        }
    }
    let spread = this.layer.spread;
    // They stay round, and reach the furthest side of their place.
    let wide = max(spread[0], spread[1]);
    let size = (settings.size[0] + settings.size[1] * this.pulse / settings.ticks) * wide;
    for (light, place) in this.lights {
        light.visible = is_there && this.pulse <= settings.ticks && place in this.lit;
        light.size = size;
    }
}

// The names follow the places of the players, and blink once the sides are accepted.
fn room_name(players, is_accepted, is_there) {
    let settings = this.settings.names;
    let middle = this.settings.middle;
    this.blink = if is_accepted { this.blink + 1 } else { 0 };
    let is_shown = is_there && this.frame >= settings.from;
    for (name, player) in this.names {
        let one = players[player];
        let far = settings.places[one.place];
        let target = spread_place([far[0], far[1], settings.depth], middle, this.layer.spread);
        let is_steady = this.frame < this.settings.through.from;
        let place = if is_steady {
            target
        } else {
            step_towards([name.x, name.y, name.z], target, settings.step)
        };
        name.place(place[0], place[1], place[2]);
        name.piece = switch one.kind {
            "joined" => settings.players[player],
            "computer" => settings.computer,
            _ => settings.closed,
        };
        let is_lit = this.blink / settings.blink_ticks % 2 == 1;
        let colour = if is_lit { settings.sides[one.place % 2] } else { settings.colour };
        name.paint(colour[0], colour[1], colour[2]);
        name.opacity = min(max(1.0 - (this.frame - settings.fading.from) / settings.fading.ticks, 0.0), 1.0);
        name.visible = is_shown;
    }
}
