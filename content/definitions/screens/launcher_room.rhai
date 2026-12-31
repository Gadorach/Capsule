// The room where the launcher waits. The player starts the game with the button `start`, which makes the logo leave.

fn start(screen) {
    let next = screen.definitions("screens")[screen.values.next].values;
    let title = screen.definitions("screens")[next.next].values;
    let room = screen.layer();
    room.light_with("title");
    room.look_with(next.flight.shot.scene);
    room.camera_frame = next.flight.shot.first;
    // In the order of the next screen, for nothing to change when it comes.
    add_pieces(room, "room", next.shadows);
    add_pieces(room, "title", title.room);
    add_pieces(room, "room", next.room);

    let logo = screen.values.logo;
    let front = screen.layer();
    front.light_with("title");
    front.look([0, 0, logo.height / 2.0 / tan((logo.field_of_view / 2.0).to_radians())], [0, 0, 0], logo.field_of_view);
    this.logo = [front.actor("logo", 0), front.actor("logo", 1)];
    // It goes on from where the room before it was, which another disc or other mods have replaced.
    this.ticks = screen.arguments.get("ticks") ?? 0;
    this.leaving = 0;
    this.show(screen);
}

fn add_pieces(layer, scene, ranges) {
    for range in ranges {
        for piece in range[0]..=range[1] {
            layer.actor(scene, piece);
        }
    }
}

fn update(screen) {
    this.ticks += 1;
    if this.leaving > 0 || screen.pressed("start") {
        this.leaving = min(this.leaving + 1, screen.values.logo.leaving.ticks);
    }
    this.show(screen);
}

// Puts the logo above the buttons, which are on the left of a wide window and at the bottom of a high one.
fn show(screen) {
    let logo = screen.values.logo;
    let height = logo.height * screen.spread[1];
    let width = logo.width * screen.spread[0];
    let is_high = height > width;
    let place = if is_high {
        #{ x: 0.0, y: height * (0.5 - logo.high.top), width: logo.high.width }
    } else {
        #{ x: logo.wide.left - width / 2.0, y: height / 2.0 - logo.wide.top, width: logo.wide.width }
    };
    let away = this.leaving / logo.leaving.ticks.to_float();
    // It has further to go in a high window.
    place.y += logo.leaving.height * screen.spread[1] * away * away;
    let angles = [];
    for axis in 0..3 {
        angles.push(logo.lean[axis] + logo.swing[axis] * sin((logo.pace[axis] * this.ticks).to_radians()));
    }
    for actor in this.logo {
        actor.place(place.x, place.y, 0.0);
        actor.size = place.width / logo.length;
        actor.turn_x = angles[0];
        actor.turn_y = angles[1];
        actor.turn_z = angles[2];
    }
    this.logo[1].spin_y = logo.turn * this.ticks;
}
