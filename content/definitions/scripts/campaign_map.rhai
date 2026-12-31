// Map of the campaign: its places, what stands over them, and the camera that goes from one to the other.
// In the functions that change it, `this` is the map.

fn new_campaign_map(screen, settings) {
    let sky = screen.layer();
    sky.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.sky.field_of_view);
    let land = screen.layer();
    land.light_with(settings.scene);
    let signs = screen.layer();
    let map = #{
        settings: settings,
        views: screen.definitions("tables")["map_views"].rows,
        ways: screen.definitions("tables")["map_ways"].rows,
        sky: sky,
        land: land,
        signs: signs,
        // Outside, `entering`, `inside` or `leaving`.
        state: "outside",
        tick: 0,
        count: 0,
        board: [],
        places: [],
        veils: [],
        clouds: new_story_clouds(screen, sky, settings.scene),
        camera: (),
    };
    map.map_fill();
    map
}

fn map_fill() {
    let settings = this.settings;
    let shadow = settings.shadow;
    // The shadow darkens what is drawn before it: the parts it covers of the places, which stand for them there.
    for place in settings.places {
        let veils = [];
        for parts in shadow.covered {
            let veil = this.land.actor(settings.scene, place.piece);
            veil.leave_out(parts.left_out);
            veil.is_early = true;
            veil.visible = false;
            veils.push(veil);
        }
        this.veils.push(veils);
    }
    this.shadow = this.land.actor(settings.scene, shadow.piece);
    this.shadow.is_flat = true;
    for place in settings.places {
        let position = place.position;
        let actor = this.land.actor(settings.scene, place.piece);
        actor.place(position[0], position[1], position[2]);
        let parts = #{ actor: actor, stars: [], marks: [] };
        if place.ring >= 0 {
            parts.ring = this.land.actor(settings.scene, place.ring);
            parts.ring.place(position[0], settings.ring_height, position[2]);
            parts.cursor = this.land.actor(settings.scene, place.cursor);
            parts.cursor.place(position[0], settings.ring_height, position[2]);
            parts.cursor.repeat(0);
        }
        parts.chaos = this.land.actor(settings.scene, settings.chaos.piece);
        let offset = place.chaos;
        parts.chaos.place(position[0] + offset[0], position[1] + offset[1], position[2] + offset[2]);
        parts.chaos.faces_camera = true;
        for sign in 0..settings.signs_per_place {
            parts.stars.push(this.map_sign(settings.stars.piece));
            parts.marks.push(this.map_sign(settings.marks.piece));
        }
        this.places.push(parts);
    }
    this.marker = this.signs.actor(settings.scene, settings.marker.piece);
    this.marker.size = settings.marker.size;
}

// A sign that beats, whose movement goes on tick by tick.
fn map_sign(piece) {
    let sign = this.signs.actor(this.settings.scene, piece);
    sign.play(0);
    sign.speed = 0.0;
    sign.zoom = this.settings.signs_size;
    sign
}

// Puts the map inside a place, or outside, without any movement.
fn map_start(progress, is_inside) {
    this.state = if is_inside { "inside" } else { "outside" };
    this.tick = 0;
    let target = this.map_target(progress);
    let seen = #{ eye: map_eye(target), focus: target.focus };
    this.camera = target;
    this.camera.seen = seen;
    this.camera.start = seen;
    this.camera.tick = this.settings.camera.ticks;
}

fn map_enter() {
    this.state = "entering";
    this.tick = 0;
}

fn map_leave() {
    if this.state == "inside" {
        this.state = "leaving";
        this.tick = 0;
    }
}

// The place reached from this one in a direction, or nothing.
fn map_next_place(progress, direction) {
    let ways = this.ways[progress.place];
    let way = ways.ways[direction];
    let detour = ways.detours[direction];
    for place in [way, detour] {
        if place == progress.previous {
            return place;
        }
    }
    for place in [way, detour] {
        if place >= 0 && place != progress.place && this.map_is_open(progress, place) {
            return place;
        }
    }
}

// Every place is open once the missions are played again.
fn map_is_open(progress, place) {
    progress.replay != () || place in progress.open
}

// How the camera looks at the map.
fn map_target(progress) {
    let camera = this.settings.camera;
    let zone = camera.zones[this.settings.places[progress.place].zone];
    let target = #{ focus: zone.focus, pitch: zone.pitch, yaw: zone.yaw, distance: zone.distance };
    if !(this.state in ["entering", "inside"]) {
        return target;
    }
    let place = progress.place;
    target.distance = camera.inside_distance;
    let arena = progress.arena.to_string();
    if camera.arenas.contains(arena) {
        let own = camera.arenas[arena];
        place = own.place;
        if "distance" in own {
            target.distance = own.distance;
        }
        if "zone" in own {
            target.pitch = camera.zones[own.zone].pitch;
            target.yaw = camera.zones[own.zone].yaw;
        }
    }
    target.focus = this.views[place].focus;
    target
}

fn map_update(screen, progress) {
    let ticks = this.settings.ticks;
    this.count += 1;
    if this.state == "entering" || this.state == "leaving" {
        this.tick += 1;
        if this.tick > ticks {
            this.state = if this.state == "entering" { "inside" } else { "outside" };
        }
    }
    this.map_move_camera(screen, progress);
    this.clouds.clouds_update(screen);
    this.map_move_shadow();
    // Share of the way into a place.
    let depth = switch this.state {
        "entering" => eased(this.tick, ticks),
        "inside" => 1.0,
        "leaving" => 1.0 - eased(this.tick, ticks),
        _ => 0.0,
    };
    for number in 0..this.places.len() {
        this.map_update_place(number, progress, depth);
    }
    let place = this.places[progress.place].actor;
    let seen = this.land.project(place);
    this.marker.place(seen.x, seen.y, 0.0);
}

// It takes some time to enter a place and to leave it, and otherwise follows what it looks at.
fn map_move_camera(screen, progress) {
    let settings = this.settings.camera;
    let target = this.map_target(progress);
    if this.state == "inside" {
        this.map_turn_camera(screen, settings);
    }
    if this.camera.tick >= settings.ticks {
        if this.state != "inside" && target.distance != this.camera.distance {
            this.camera.start = this.camera.seen;
            this.camera.tick = 0;
        }
        this.camera.distance = target.distance;
    }
    this.camera.pitch += (target.pitch - this.camera.pitch) * settings.turn_share;
    this.camera.yaw += (target.yaw - this.camera.yaw) * settings.turn_share;
    target.pitch = this.camera.pitch;
    target.yaw = this.camera.yaw;
    let eye = map_eye(target);
    if this.camera.tick < settings.ticks {
        this.camera.tick += 1;
        let share = eased(this.camera.tick, settings.ticks);
        this.camera.seen = #{
            eye: between(this.camera.start.eye, eye, share),
            focus: between(this.camera.start.focus, target.focus, share),
        };
    } else {
        this.camera.seen = #{
            eye: between(this.camera.seen.eye, eye, settings.move_share),
            focus: between(this.camera.seen.focus, target.focus, settings.move_share),
        };
    }
    this.land.look(this.camera.seen.eye, this.camera.seen.focus, settings.field_of_view);
}

// The shadow swells and turns far behind the land, and fills the picture.
fn map_move_shadow() {
    // Reading a part of the settings copies this part only.
    let shadow = this.settings.shadow;
    let seen = this.camera.seen;
    let ahead = [seen.focus[0] - seen.eye[0], seen.focus[1] - seen.eye[1], seen.focus[2] - seen.eye[2]];
    let distance = (ahead[0] ** 2 + ahead[1] ** 2 + ahead[2] ** 2).sqrt();
    let place = between(seen.eye, seen.focus, shadow.distance / distance);
    this.shadow.place(place[0], place[1], place[2]);
    this.shadow.width = shadow.size * (1.0 + shadow.swing * cos(this.count * shadow.pulse));
    this.shadow.height = shadow.size * (1.0 + shadow.swing * sin(this.count * shadow.pulse));
    this.shadow.look = (this.count % shadow.ticks).to_float() / shadow.ticks;
}

// The player turns the camera a little.
fn map_turn_camera(screen, settings) {
    let ways = [["view_up", -1.0, 0.0], ["view_down", 1.0, 0.0], ["view_right", 0.0, -1.0], ["view_left", 0.0, 1.0]];
    for way in ways {
        if screen.held(way[0]) {
            this.camera.pitch += way[1] * settings.player_pitch;
            this.camera.yaw += way[2] * settings.player_yaw;
        }
    }
}

fn map_eye(target) {
    let pitch = target.pitch.to_radians();
    let yaw = target.yaw.to_radians();
    [
        target.focus[0] + target.distance * sin(yaw),
        target.focus[1] + target.distance * sin(pitch),
        target.focus[2] + target.distance * cos(yaw),
    ]
}

fn between(from, to, share) {
    [
        from[0] + (to[0] - from[0]) * share,
        from[1] + (to[1] - from[1]) * share,
        from[2] + (to[2] - from[2]) * share,
    ]
}

fn map_update_place(number, progress, depth) {
    let is_open = this.map_is_open(progress, number);
    let place = this.settings.places[number];
    let actor = this.places[number].actor;
    let is_current = number == progress.place;
    // The other places go away from the one the player enters, except those that belong to it.
    let stays = is_current || "stays" in place || "stays_near" in place && place.stays_near == progress.place;
    let is_shown = is_open && (stays || depth < 1.0);
    actor.visible = is_shown && !("is_seen" in place && !place.is_seen);
    if place.turn != 0.0 {
        actor.turn_y += place.turn;
    }
    let position = place.position;
    if !stays {
        let centre = this.settings.places[progress.place].position;
        let anchor = if "anchor" in place { this.settings.places[place.anchor].position } else { position };
        for axis in [0, 2] {
            position[axis] += (anchor[axis] - centre[axis]) * this.settings.push * depth;
        }
    }
    actor.place(position[0], position[1], position[2]);
    let key = number.to_string();
    let dress = if progress.replay == () && key in progress.looks { progress.looks[key] } else { 0 };
    actor.look = this.settings.looks[dress] + (1.0 + sin(this.count * this.settings.pulse)) / 2.0;
    let is_covered = dress == this.settings.shadow.dress;
    actor.leave_out(if is_covered { this.settings.shadow.uncovered.left_out } else { [] });
    for veil in this.veils[number] {
        veil.visible = is_covered && actor.visible;
        veil.look = actor.look;
        veil.turn_y = actor.turn_y;
        veil.place(position[0], position[1], position[2]);
    }

    let outside = 1.0 - depth;
    if place.ring >= 0 {
        let is_home = number == progress.home;
        let ring = this.places[number].ring;
        ring.visible = is_open && !is_current && !is_home && outside > 0.0;
        ring.look = this.settings.ring_looks[dress];
        ring.opacity = this.settings.ring_opacity * outside;
        let cursor = this.places[number].cursor;
        cursor.visible = is_open && (is_current || is_home && outside > 0.0);
        let colour = if is_current { this.settings.cursor_colour } else { this.settings.home_colour };
        cursor.red = colour[0];
        cursor.green = colour[1];
        cursor.blue = colour[2];
    }
    this.map_update_signs(number, is_open, if is_current { 1.0 } else { outside });
}

// The signs over a place: what waits there, and how hard it is.
fn map_update_signs(number, is_open, outside) {
    let parts = this.places[number];
    let board = this.board[number];
    parts.chaos.visible = is_open && board.is_chaotic && outside > 0.0;
    parts.chaos.opacity = outside;
    parts.chaos.turn_z += this.settings.chaos.turn;
    let is_shown = is_open && outside > 0.0 && this.settings.places[number].has_signs;
    if !is_shown {
        for sign in 0..this.settings.signs_per_place {
            parts.stars[sign].visible = false;
            parts.marks[sign].visible = false;
        }
        return;
    }
    let seen = this.land.project(parts.actor);
    let marks = [];
    let star_settings = this.settings.stars;
    let mark_settings = this.settings.marks;
    let left = seen.x + this.settings.signs_x;
    let gap = this.settings.signs_gap;
    for mark in 0..mark_settings.count {
        if (board.marks >> mark) % 2 == 1 {
            marks.push(mark);
        }
    }
    for sign in 0..this.settings.signs_per_place {
        let x = left + gap * sign;
        let star = parts.stars[sign];
        star.visible = sign < board.stars.len();
        if star.visible {
            star.place(x, seen.y + star_settings.y, 0.0);
            star.frame = this.count % star_settings.ticks;
            star.opacity = outside;
            star.look = if board.stars[sign] > 0 { 1.0 } else { 0.0 };
        }
        let mark = parts.marks[sign];
        mark.visible = sign < marks.len();
        if mark.visible {
            let share = (this.count % mark_settings.ticks).to_float() / mark_settings.ticks;
            mark.place(x, seen.y + mark_settings.y + mark_settings.swing * sin(share * 2.0 * PI()), 0.0);
            mark.frame = this.count % mark_settings.ticks;
            mark.opacity = outside;
            mark.look = marks[sign];
        }
    }
}
