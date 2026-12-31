// The controllers of the players in the room of the versus, their cables and their numbers.
// In the functions that change it, `this` is the whole of them.

fn new_versus_devices(layer, settings) {
    let devices = #{
        layer: layer,
        settings: settings,
        // The stand of the controllers, whose movement goes with the camera.
        stand: layer.actor(settings.scene, settings.stand),
        // What only gives the place of the stand.
        mark: layer.actor(settings.scene, settings.stand),
        players: [],
        sparks: [],
        // What stands for the number of a player where the machine plays.
        machines: [],
    };
    devices.stand.play(0);
    devices.stand.speed = 0.0;
    devices.mark.visible = false;
    for player in 0..4 {
        let device = #{
            place: (),
            turns: [0.0, 0.0],
            plug_place: (),
            // How much its cable is lit.
            lit: 0.0,
            beat: 0,
        };
        for part in ["device", "plug", "cable", "light"] {
            device[part] = put_plain(layer, settings.scene, settings.pieces[part], [0.0, 0.0, 0.0]);
        }
        for part in ["number", "ring"] {
            let piece = settings.pieces[part] + if part == "number" { player } else { 0 };
            device[part] = put_plain(layer, settings.scene, piece, [0.0, 0.0, 0.0]);
            device[part].is_flat = true;
        }
        devices.players.push(device);
        let corner = layer.held(settings.far.holds[player]);
        devices.machines.push(put_plain(corner, settings.scene, settings.far.machine, settings.far.places[player]));
    }
    devices
}

// Sends a spark from the controller of a player along its cable.
fn devices_spark(player, step) {
    let settings = this.settings;
    let actor = put_plain(this.layer, settings.scene, settings.spark.piece, [0.0, 0.0, 0.0]);
    this.sparks.push(#{ player: player, way: 0.0, step: step, tick: 0, actor: actor });
}

// Moves everything by one tick, at a frame of the camera, `left` being what the camera has not gone through.
// Each player has a `figure`, where its controller goes to, and tells whether it `is_seen` and `is_connected`.
fn devices_draw(screen, players, frame, left, jumps) {
    let settings = this.settings;
    let is_there = left > 0.0;
    this.stand.frame = frame;
    this.stand.opacity = left;
    this.stand.visible = is_there;
    this.mark.follow(this.stand, 0);
    let base = [this.mark.x, this.mark.y, this.mark.z];
    let ends = [];
    for player in 0..4 {
        let one = players[player];
        this.players[player].device_move(settings, one, player, jumps);
        ends.push(this.players[player].device_put(settings, one, base, this.layer.spread, frame, left));
    }
    for player in 0..4 {
        let machine = this.machines[players[player].place];
        machine.visible = left < 1.0 && players[player].kind == "computer";
        machine.opacity = 1.0 - left;
    }
    let going = [];
    for spark in this.sparks {
        spark.way += spark.step;
        if spark.way >= 1.0 || players[spark.player].kind != "joined" {
            this.layer.remove(spark.actor);
            continue;
        }
        spark.tick += 1;
        let from = ends[spark.player][0];
        let to = ends[spark.player][1];
        let way = spark.way;
        spark.actor.place(
            from[0] + (to[0] - from[0]) * way,
            from[1] + (to[1] - from[1]) * way,
            from[2] + (to[2] - from[2]) * way
        );
        let draws = settings.spark.draws;
        spark.actor.size = settings.spark.sizes[spark.tick % 2] + screen.random(draws) / draws.to_float();
        spark.actor.turn_x = 360.0 * screen.random(draws) / draws;
        spark.actor.turn_y = 360.0 * screen.random(draws) / draws;
        spark.actor.turn_z = 360.0 * screen.random(draws) / draws;
        going.push(spark);
    }
    this.sparks = going;
}

// Brings a controller, which `this` is, nearer to where it goes.
fn device_move(settings, one, player, jumps) {
    let figure = one.figure;
    let plug = settings.plug;
    let far = if !one.is_seen {
        plug.depths.absent
    } else if !one.is_connected {
        plug.depths.unplugged
    } else {
        plug.depths.plugged
    };
    let plug_target = [plug.columns[player], plug.height, far];
    if jumps || this.place == () {
        this.place = figure.place;
        this.turns = figure.turns;
        this.plug_place = plug_target;
    } else {
        this.place = step_towards(this.place, figure.place, settings.step);
        this.plug_place = step_towards(this.plug_place, plug_target, settings.step);
        for axis in 0..2 {
            this.turns[axis] = step_to(this.turns[axis], figure.turns[axis], settings.turn_step);
        }
    }
    let is_joined = one.kind == "joined";
    this.lit = step_to(this.lit, if is_joined { 1.0 } else { 0.0 }, settings.lighting);
    this.beat = if is_joined && this.lit >= 1.0 { next_beat(this.beat, settings.beat) } else { 0 };
}

// Shows a controller, which `this` is, on its stand, and gives both ends of its cable.
fn device_put(settings, one, base, spread, frame, left) {
    let far = settings.far;
    let is_known = one.is_seen && (frame < far.from || one.kind == "joined");
    let is_seen = is_known && left > 0.0;
    let place = sum_places(base, spread_place(this.place, settings.middle, spread));
    if spread[1] > 1.0 {
        place[1] = max(place[1], settings.lowest);
    }
    let plug = sum_places(base, this.plug_place);
    let from = sum_places(place, turned_place(this.turns, settings.cable.start));
    let is_named = is_known && this.lit >= 1.0 && frame != 0;
    this.device.visible = is_seen;
    this.plug.visible = is_seen;
    this.cable.visible = is_seen;
    this.light.visible = is_seen && this.lit > 0.0;
    this.number.visible = is_named;
    this.ring.visible = is_named && frame < far.from;
    if !is_known {
        return [from, plug];
    }
    this.device.place(place[0], place[1], place[2]);
    this.device.turn_x = this.turns[0];
    this.device.turn_y = this.turns[1];
    this.plug.place(plug[0], plug[1], plug[2]);
    let along = [plug[0] - from[0], plug[1] - from[1], plug[2] - from[2]];
    let square = along[0] ** 2 + along[1] ** 2 + along[2] ** 2;
    let slope = along[1] / square;
    for cable in [this.cable, this.light] {
        cable.place(from[0], from[1], from[2]);
        cable.aim([-along[0] * slope, 1.0 - along[1] * slope, -along[2] * slope], along);
        cable.depth = square.sqrt() / settings.cable.length;
    }
    this.light.shape = this.lit;
    for part in [this.device, this.plug, this.cable, this.light] {
        part.opacity = left;
    }
    if !is_named {
        return [from, plug];
    }
    let at = sum_places(place, turned_place(this.turns, settings.number_place));
    let end = far.places[one.place];
    let hold = far.holds[one.place];
    let gone = 1.0 - left;
    let size = if frame < far.from { beat_size(this.beat, settings.beat) } else { [1.0 + left, 1.0 + left] };
    for part in [this.number, this.ring] {
        part.place(
            at[0] + (end[0] - at[0]) * gone,
            at[1] + (end[1] - at[1]) * gone,
            at[2] + (end[2] - at[2]) * gone
        );
        part.hold = [hold[0] * gone, hold[1] * gone];
        part.width = size[0];
        part.height = size[1];
    }
    [from, plug]
}

// A place that is turned around the X axis, then around the Y axis.
fn turned_place(turns, place) {
    let across = turns[0].to_radians();
    let around = turns[1].to_radians();
    let height = place[1] * across.cos() - place[2] * across.sin();
    let depth = place[1] * across.sin() + place[2] * across.cos();
    [
        place[0] * around.cos() + depth * around.sin(),
        height,
        depth * around.cos() - place[0] * around.sin(),
    ]
}
