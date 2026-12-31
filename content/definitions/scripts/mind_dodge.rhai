// How a unit the machine plays escapes the attacks, and what it does when it is hit.
// In the functions that change it, `this` is the mind.

// Begins to escape something, if the unit has a chance to.
fn escapes() {
    let is_grounded = this.me.grounded;
    if !is_grounded && !this.has_fuel() || !this.wants_to_dodge() {
        return false;
    }
    this.enter(if is_grounded { "dodge" } else { "dodge_in_air" });
    true
}

// Whether the unit has a chance to escape something now. It has then chosen the direction of its step.
fn wants_to_dodge() {
    let me = this.me;
    if this.holds_its_place() || this.engagement == "wait" || this.refuses.dodge || is_attacking(me) {
        return false;
    }
    if !me.can(this.escape_role()) || !this.is_due("dodge") {
        return false;
    }
    for unit in me.touched_units {
        if unit.team != me.team {
            this.dodge_way = this.way;
            return true;
        }
    }
    for shot in this.world.shots {
        if shot.team != me.team && this.dodges_shot(shot) {
            return true;
        }
    }
    let is_striker = this.attack != () && this.attack.kind == "strike";
    let distance = if is_striker { this.values.dodge.strike_distance } else { this.values.dodge.distance };
    for unit in this.world.units {
        if unit.team == me.team || !is_attacking(unit) || me.position.distance(unit.position) > distance {
            continue;
        }
        let aimed = unit.target;
        if aimed != () && aimed.id == me.id {
            let way = unit.position.heading_to(me.position);
            this.dodge_way = this.from_view(this.side_step(way, this.luck.draw(2) == 0));
            return true;
        }
    }
    false
}

// The action the unit escapes with.
fn escape_role() {
    switch this.motion {
        "plane" => "fly_boost",
        "floater" => "dash",
        _ => if this.me.grounded { "dash" } else { "boost_start" },
    }
}

// Steps aside from a shot that will soon arrive, if it comes straight to the unit.
fn dodges_shot(shot) {
    let me = this.me;
    let distance = me.position.distance(shot.position);
    let closing = this.last_place.distance(shot.previous) - distance;
    if closing <= 0.0 || distance / closing > this.values.dodge.shot_ticks {
        return false;
    }
    let way = me.position.heading_to(shot.position);
    let turn = angle_between(way, this.last_place.heading_to(shot.previous));
    if abs(turn) > this.values.dodge.shot_turn {
        return false;
    }
    this.dodge_way = this.from_view(this.side_step(way, turn >= 0.0));
    true
}

// A direction across a way, on the side that is free, or on the one that is preferred.
fn side_step(way, prefers_left) {
    let sides = this.free_sides(way);
    let goes_left = sides == "left" || sides == "both" && prefers_left;
    if goes_left { way + 90.0 } else { way - 90.0 }
}

// Whether the unit has room on the "left" of a way, on its "right", or as much on "both" sides.
fn free_sides(way) {
    let has_left = this.has_side_room(way + 90.0);
    let has_right = this.has_side_room(way - 90.0);
    if has_left == has_right { "both" } else if has_left { "left" } else { "right" }
}

fn has_side_room(way) {
    let from = this.me.centre;
    let to = from.in_direction(way, this.values.dodge.side);
    this.world.is_inside(to) && this.world.wall_between(from, to) == ()
}

// A quick step on the ground: the stick is let go, then goes full one way, until the step starts.
fn dodge() {
    let me = this.me;
    if !me.grounded && this.motion != "floater" || !me.can("dash") {
        this.rest();
        return;
    }
    let is_stepping = me.stance == "stepping";
    switch this.step {
        "begin" => {
            if is_stepping {
                this.begin_step();
            } else {
                this.step = "push";
            }
        }
        "push" => {
            this.lean(this.dodge_way, this.values.full_tilt);
            if is_stepping {
                this.begin_step();
            } else {
                this.step = "begin";
            }
        }
        "hold" => {
            this.lean(this.dodge_way, this.values.full_tilt);
            if !is_stepping || this.wait < 1 {
                this.rest();
            } else {
                this.wait -= 1;
            }
        }
    }
}

fn begin_step() {
    this.step = "hold";
    this.wait = this.values.dodge.ticks + this.luck.draw(this.values.dodge.draw);
    this.lean(this.dodge_way, this.values.full_tilt);
}

// A quick move in the air, as long as something comes.
fn dodge_in_air() {
    let me = this.me;
    if me.grounded || !me.can("boost_start") {
        this.rest();
        return;
    }
    this.press("jump");
    let is_moving = me.stance == "boosting" || me.stance == "stepping";
    switch this.step {
        "begin" => {
            this.step = if is_moving { "hold" } else { "push" };
        }
        "push" => {
            if is_moving {
                this.step = "hold";
            } else {
                this.lean(this.dodge_way, this.values.full_tilt);
                this.step = "begin";
            }
        }
        "hold" => {
            this.lean(this.dodge_way, this.values.full_tilt);
            if me.stance == "boosting" && this.is_shot_at() && this.world.is_inside(me.position) {
                return;
            }
            if this.flies {
                this.hops = 0;
                this.rest();
            } else {
                this.state = "walk";
                this.step = "land";
                this.begin_hops(this.draw_hops());
            }
        }
    }
}

// Whether something that follows the unit has not passed it yet.
fn is_shot_at() {
    let me = this.me;
    for shot in this.world.shots {
        if shot.target == me.id && shot.position.distance(me.centre) <= shot.previous.distance(me.centre) {
            return true;
        }
    }
    false
}

// The unit has been hit.
fn fall() {
    this.enter("hurt");
    this.stays_down = this.luck.draw(2) == 0;
}

fn recover() {
    let me = this.me;
    if !is_hurt(me) {
        this.enter("decide");
        this.timers.idle = 0;
        return;
    }
    if is_thrown_down(me) {
        // Half of the time it finds its balance or gets up as soon as it can.
        if !this.stays_down {
            this.tap("jump");
        }
        if this.engagement in ["hold_high", "hold_still"] {
            this.engagement = "fight";
        }
    }
    let is_thrown = me.stance == "hurt" && !me.grounded;
    if this.step == "begin" && is_thrown {
        if this.luck.draw(this.values.dodge.still_draw) == 0 {
            this.step = "end";
        } else {
            this.step = "lean";
            this.wait = this.values.dodge.fall_ticks + this.luck.draw(this.values.dodge.fall_draw);
            this.way = 180.0 + this.pick_direction("escapes");
            this.wall = 0;
        }
    } else if this.step == "lean" {
        if !is_thrown {
            if this.wait < 1 {
                this.step = "end";
            } else {
                this.wait -= 1;
            }
            if this.pushes_wall(me.touches_wall) {
                this.step = "end";
            }
        }
        this.lean(this.way, this.values.walk_tilt);
    }
}

// Whether a hit makes a unit fall, or has laid it on the ground.
fn is_thrown_down(unit) {
    unit.does("knockdown") || unit.does("tumble") || unit.does("downed")
}
