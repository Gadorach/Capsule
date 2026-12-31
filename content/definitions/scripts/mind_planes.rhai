// How the machine plays the borgs that never land: the planes, which the stick turns, and those that float, which it moves.
// In every function, `this` is the mind.

fn fly_on() {
    switch this.state {
        "decide" => this.plan_flight(),
        "walk" => this.fly_to_destination(),
        "walk_and_shoot" => {
            this.may_shoot_on();
            this.phase = "begin";
            this.turn_to_aim();
        }
        "dodge_in_air" => {
            if this.motion == "plane" { this.swerve(); } else { this.dodge(); }
            return;
        }
    }
    if this.motion == "plane" {
        this.command.side = this.side;
        this.command.ahead = this.height_with_stick();
    } else {
        this.lean(this.way, this.values.full_tilt);
        if this.is_ground_ahead() || this.height_over_floor() < this.altitude - this.values.planes.height_margin {
            this.press("jump");
        }
    }
}

fn plan_flight() {
    if this.escapes_flying() {
        return;
    }
    if this.timers.idle < 1 {
        this.choose_destination();
        this.begin_walk();
    } else {
        this.timers.idle -= 1;
    }
}

fn escapes_flying() {
    if !this.has_fuel() || !this.wants_to_dodge() {
        return false;
    }
    this.enter("dodge_in_air");
    if this.dodge_way != () {
        // It climbs, and turns unless the way is across its own.
        let turn = angle_between(this.me.facing, this.view + this.dodge_way);
        let across = this.values.planes.across;
        this.side = if abs(turn) >= across[0] && abs(turn) <= across[1] { 0.0 } else if turn >= 0.0 { 1.0 } else { -1.0 };
        this.ahead = -1.0;
    }
    true
}

fn fly_to_destination() {
    if this.escapes_flying() {
        return;
    }
    if this.motion == "plane" {
        this.drive_boost();
    }
    let target = this.me.target;
    let turn = if target == () { 180.0 } else { abs(this.turn_towards(target.target_point)) };
    // It shoots more often at a target it faces.
    for faced in this.values.planes.faced {
        if turn < faced {
            this.pass_time("quick_shot");
            this.pass_time("shot");
        }
    }
    let widest = this.own("shot_turn", this.values.planes.shot_turn);
    if this.wants_to_shoot() && turn < widest {
        this.shoot_on_the_move();
        this.turn_to_aim();
        return;
    }
    let near = if this.motion == "plane" { this.values.places.near } else { this.values.planes.near_floating };
    this.walk_ticks = max(this.walk_ticks - 1, 0);
    if this.walk_ticks == 0 || this.is_near_destination(near) {
        this.rest();
    } else {
        this.turn_to(this.destination);
    }
}

// A plane goes faster to a far place that is ahead, once its gauge is full.
fn drive_boost() {
    let is_boosting = this.me.stance == "boosting";
    switch this.phase {
        "begin" => {
            let is_ahead = abs(this.turn_towards(this.destination)) < this.values.planes.straight;
            if is_ahead && this.can_climb() && !this.is_near_destination(this.values.planes.far) {
                this.phase = "push";
            }
        }
        "push" => {
            if is_boosting {
                this.press("jump");
                this.phase = "boost";
            } else {
                this.tap("jump");
            }
        }
        "boost" => {
            this.press("jump");
            if !is_boosting || this.is_near_destination(this.values.planes.near_boosting) {
                this.phase = "begin";
            }
        }
    }
}

// A quick move of a plane, for a while.
fn swerve() {
    if this.step == "begin" {
        if this.me.stance == "boosting" {
            this.press("jump");
            this.step = "hold";
            this.wait = this.values.dodge.ticks;
        } else {
            this.tap("jump");
        }
    } else {
        this.press("jump");
        if this.wait < 1 {
            this.rest();
        } else {
            this.wait -= 1;
        }
    }
    this.command.side = this.side;
    this.command.ahead = this.ahead;
}

// Turn from what the unit faces to a place, to its left when it is positive.
fn turn_towards(place) {
    angle_between(this.me.facing, this.me.position.heading_to(place))
}

fn turn_to_aim() {
    if this.me.target != () {
        this.turn_to(this.me.target.target_point);
    }
}

fn turn_to(place) {
    if this.motion == "floater" {
        this.way = this.from_view(this.me.position.heading_to(place));
        return;
    }
    let turn = this.turn_towards(place);
    let straight = this.values.planes.straight;
    this.side = if turn >= straight { 1.0 } else if turn <= -straight { -1.0 } else { 0.0 };
}

// Tilt of the stick that brings a plane to its height: it dives when it is ahead, and climbs when it is back.
fn height_with_stick() {
    if this.is_ground_ahead() {
        return -1.0;
    }
    let height = this.height_over_floor() - this.altitude;
    let margin = this.values.planes.height_margin;
    if height > margin { 1.0 } else if height < -margin { -1.0 } else { 0.0 }
}

// Whether the ground ahead is higher than the unit.
fn is_ground_ahead() {
    let me = this.me;
    let world = this.world;
    let top = world.top;
    for step in 1..=this.values.planes.ground_steps {
        let place = me.position.in_direction(me.facing, this.values.planes.ground_step * step);
        if world.floor(place, top) > me.y {
            return true;
        }
    }
    false
}
