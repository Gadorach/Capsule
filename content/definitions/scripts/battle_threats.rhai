// The arrows that tell the player where an enemy aims from, and where a shot comes from.
// In the functions that change it, `this` is the arrows, or one of them.
// Each one has the settings: handing them over at every step would copy them all.

// `layers` has the layer of each side.
fn new_battle_threats(settings, layers) {
    let arrows = [];
    for index in 0..settings.sides.len() {
        let side = settings.sides[index];
        let arrow = #{ settings: settings, size: side.size, state: "away", shown: (), wait: 0, phase: 0.0 };
        for state in settings.states {
            let parts = [];
            for position in 0..side[state].len() {
                let place = side.places[state][position];
                let part = side[state][position];
                let actor = gauge_put(layers[index], settings.scene, part.piece, [place[0], place[1], settings.depths[position]]);
                actor.turn_y = part.turns[0];
                actor.turn_z = part.turns[1];
                parts.push(actor);
            }
            arrow[state] = parts;
        }
        arrows.push(arrow);
    }
    #{ settings: settings, arrows: arrows }
}

// `unit` is the position of the unit in the battle, and `view` is where its player looks.
fn threats_update(screen, unit, view) {
    let eye = screen.battle.units[unit].position;
    let aims = this.threats_of_units(screen, unit, view, eye);
    let shots = this.threats_of_projectiles(screen, unit, view, eye);
    if "dizzy" in screen.battle.units[unit].conditions {
        aims = threats_exchanged(aims);
        shots = threats_exchanged(shots);
    }
    for side in 0..this.arrows.len() {
        let state = if shots[side] { "shot" } else if aims[side] { "aim" } else { "away" };
        if this.arrows[side].threat_become(state) && state == "aim" {
            screen.say(unit, "targeted", side);
        }
        this.arrows[side].threat_draw();
    }
}

fn threats_of_units(screen, aimed, view, eye) {
    let sides = [false, false, false, false];
    let team = screen.battle.units[aimed].team;
    for position in screen.battle.units[aimed].aimed_by {
        if screen.battle.units[position].team != team {
            let place = screen.battle.units[position].position;
            sides[threat_side(this.settings.ahead, this.settings.aside, place, eye, view)] = true;
        }
    }
    sides
}

// A dizzy unit takes its left for its right.
fn threats_exchanged(sides) {
    [sides[0], sides[3], sides[2], sides[1]]
}

// Only what goes towards the player counts.
fn threats_of_projectiles(screen, aimed, view, eye) {
    let sides = [false, false, false, false];
    let limit = cos(this.settings.cone.to_radians());
    for position in screen.battle.units[aimed].shot_by {
        let projectile = screen.battle.projectiles[position];
        let gap = 0.0;
        let along = 0.0;
        for axis in 0..3 {
            let way = eye[axis] - projectile.place[axis];
            gap += way * way;
            along += way * projectile.way[axis];
        }
        if along >= limit * sqrt(gap) {
            sides[threat_side(this.settings.ahead, this.settings.aside, projectile.place, eye, view)] = true;
        }
    }
    sides
}

// Where a place is for someone who looks at a direction: ahead, to the left, behind or to the right.
fn threat_side(ahead, aside, place, eye, view) {
    let way = atan(place[0] - eye[0], place[2] - eye[2]).to_degrees() - view;
    let turn = way - 360.0 * floor((way + 180.0) / 360.0);
    if abs(turn) <= ahead {
        0
    } else if abs(turn) > aside {
        2
    } else if turn > 0.0 {
        1
    } else {
        3
    }
}

// A shot shows at once; everything else waits until the arrow has been seen.
// Tells whether the arrow has changed.
fn threat_become(state) {
    let can_change = this.wait == 0 || this.state == "away" || (this.state == "aim" && state == "shot");
    let changes = this.state != state && can_change;
    if changes {
        this.state = state;
        this.wait = this.settings.ticks;
        if state == "aim" {
            this.aim[1].play(0);
        }
    }
    this.wait = max(this.wait - 1, 0);
    changes
}

fn threat_draw() {
    if this.shown != this.state {
        this.shown = this.state;
        for state in this.settings.states {
            for part in this[state] {
                part.visible = this.state == state;
            }
        }
    }
    if this.state == "aim" {
        this.aim[0].visible = this.aim[1].frame >= this.settings.late;
        this.aim[0].width = this.size;
        this.aim[0].height = this.size;
    }
    if this.state == "shot" {
        let beat = this.settings.beat;
        this.phase += beat.turn;
        for part in this.shot {
            part.size = beat.size + beat.change * sin(this.phase.to_radians());
        }
    }
}
