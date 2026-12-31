// How a unit the machine plays goes to its destination: it walks, jumps over what is on its way, and flies when it is far.
// In every function, `this` is the mind.

fn begin_walk() {
    this.wall = 0;
    this.state = "walk";
    this.step = "run";
    let me = this.me;
    if !this.is_riding && me.y + me.height < this.destination.y && this.has_ceiling(me.position) {
        this.leave_ceiling();
    }
}

fn walk() {
    this.walk_ticks = max(this.walk_ticks - 1, 0);
    switch this.step {
        "run" | "leave_ceiling" => {
            if this.me.stance != "running" {
                this.state = "walk";
            }
            if this.may_shoot_on() {
                this.run_on();
            }
        }
        "take_off" | "take_off_there" => {
            this.state = "walk";
            this.take_off();
        }
        "climb" | "climb_there" => {
            if this.may_shoot_on() {
                this.climb_on();
            }
        }
        "leap" => {
            this.state = "walk";
            this.leap();
        }
        "fly" => {
            if this.may_shoot_on() {
                this.fly();
            }
        }
        "land" => {
            if this.may_shoot_on() {
                this.come_down();
            }
        }
    }
}

// Walks to a place without a ceiling first, then up to its destination.
fn leave_ceiling() {
    this.step = "leave_ceiling";
    this.saved_destination = this.destination;
    this.find_clear_place(this.me.position);
}

fn walk_to_destination(tilt) {
    this.way = this.from_view(this.me.position.heading_to(this.destination));
    if this.is_riding {
        // The stick is pushed ahead or full to a side, never back.
        let corner = this.values.walk.ride_corner;
        this.way = if abs(this.way) < corner || abs(this.way) > 180.0 - corner { 0.0 } else if this.way > 0.0 { 90.0 } else { -90.0 };
    }
    this.lean(this.way, tilt);
}

fn run_on() {
    let me = this.me;
    this.climb.is_steep = false;
    this.landing_ticks = max(this.landing_ticks - 1, 0);

    let is_walking = this.state == "walk";
    if is_walking {
        if this.wants_to_dodge() {
            this.enter("dodge");
            return;
        }
        if this.wants_to_strike() {
            this.enter("strike");
            return;
        }
        if this.wants_to_shoot() {
            this.shoot_on_the_move();
        }
    }
    if this.step == "run" && (this.walk_ticks == 0 || this.has_arrived()) {
        if is_walking {
            this.rest();
            return;
        }
        this.choose_destination();
    }
    this.walk_to_destination(this.values.walk_tilt);

    if !me.grounded && !this.flies && !this.is_riding {
        this.step = "land";
        this.begin_hops(this.draw_hops());
        return;
    }
    if this.step == "leave_ceiling" {
        if this.walk_ticks == 0 || !this.has_ceiling(me.position) {
            this.step = "take_off_there";
            this.destination = this.saved_destination;
            this.time_walk();
        }
        return;
    }

    let may_fly = !attacks_with_whole_body(me) && this.can_climb();
    if this.landing_ticks > 0 {
        if may_fly && this.has_room() && !this.is_near_destination(this.values.places.far) {
            this.step = "leap";
        }
        if this.can_climb() && this.way_ahead() != "nothing" {
            this.step = "take_off";
        }
    } else if !this.is_riding && me.y + me.height < this.destination.y && this.has_ceiling(me.position) {
        this.leave_ceiling();
    } else {
        let obstacle = this.way_ahead();
        if obstacle == "ceiling" {
            if !this.is_riding { this.leave_ceiling(); }
        } else if obstacle == "obstacle" && this.can_climb() {
            this.step = "take_off";
        }
        let way = this.destination - me.position;
        if way.y > 0.0 && way.y >= this.values.walk.steep * way.length() && this.can_climb() {
            this.step = "take_off";
            this.climb.is_steep = true;
        }
        let ticks = if this.flies { this.values.walk.leap_ticks_flying } else { this.values.walk.leap_ticks };
        if this.clock % ticks == 0 && may_fly && this.has_room() && !this.is_near_destination(this.values.places.far) {
            this.step = "leap";
        }
    }

    // A unit that pushes a wall for a while steps aside.
    if this.pushes_wall(me.touches_wall) {
        let sides = this.free_sides(me.facing);
        this.dodge_way = if sides == "right" || sides == "both" && this.luck.draw(2) == 1 { -90.0 } else { 90.0 };
        this.enter("dodge");
    }
}

fn has_arrived() {
    let near = this.values.places.near;
    if this.flies {
        this.is_near_destination(near)
    } else {
        this.me.position.distance(this.destination) <= near
    }
}

// Whether the unit pushes something for too long.
fn pushes_wall(is_pushing) {
    if !is_pushing {
        this.wall = max(this.wall - 1, 0);
        return false;
    }
    this.wall += this.values.walk.wall_push;
    if this.wall < this.values.walk.wall_limit {
        return false;
    }
    this.wall = 0;
    true
}

// A borg with an engine waits until its gauge is full.
fn can_climb() {
    this.flies || !this.has_engine || this.me.gauge >= this.borg.movement.gauge.maximum
}

// Whether the unit can still move by itself in the air.
fn has_fuel() {
    !this.has_engine || this.me.gauge > 0
}

fn take_off() {
    let me = this.me;
    if !this.has_ceiling(me.position) && (this.step == "take_off" || this.destination.y < me.y) {
        this.walk_to_destination(this.values.walk_tilt);
    }
    let leaves_riding = this.is_riding && this.own("jumps_riding", false);
    if me.does("jump") || me.does("fall") || leaves_riding {
        this.step = if this.step == "take_off" { "climb" } else { "climb_there" };
        this.wait = this.values.walk.climb_ticks;
        this.climb.tries = this.values.walk.climb_tries;
        this.climb.has_failed = false;
        this.climb.start = me.y;
        this.climb.top = me.feet;
        this.press("jump");
    } else if me.does("prepare_jump") || is_air_jumping(me) {
        this.press("jump");
    } else {
        this.tap("jump");
    }
}

// Jumps again in the air.
fn is_air_jumping(unit) {
    unit.does("air_jump") || unit.does("air_jump_rise") || unit.does("relaunch") || unit.does("relaunch_rise")
}

fn climb_on() {
    let me = this.me;
    if this.climb.top.y < me.feet.y {
        this.climb.top = me.feet;
    }
    if this.escapes() {
        return;
    }
    if this.wants_to_strike() {
        this.enter("strike");
        return;
    }
    if this.wants_to_shoot() {
        this.shoot_on_the_move();
    }

    let goes_there = this.step == "climb_there";
    let is_steep = this.climb.is_steep;
    let must_rise = this.has_wall_ahead(goes_there) || me.touches_obstacle || is_steep && me.feet.y < this.destination.y;
    if !this.has_ceiling(me.position) && !me.touches_ceiling && !is_steep {
        if !goes_there || this.destination.y < me.y || this.climb.tries == 0 && !must_rise {
            this.walk_to_destination(this.values.walk_tilt);
        }
    }
    if goes_there && me.feet.y < this.destination.y + this.borg.body.hip_height {
        must_rise = true;
    }
    if must_rise {
        this.rise();
    } else if this.has_engine && !this.flies {
        this.step = "fly";
        this.phase = "begin";
    } else {
        this.step = "land";
        this.begin_hops(this.draw_hops());
    }

    if me.grounded {
        this.step = "run";
    } else if this.pushes_wall(me.touches_ceiling) {
        this.step = "land";
        this.begin_hops(this.draw_hops());
    }
}

// Whether a wall, a floor or an obstacle is just ahead of the unit, from its feet to its head.
fn has_wall_ahead(goes_there) {
    let me = this.me;
    let walk = this.values.walk;
    let from = me.feet;
    let to = this.destination;
    to.y = from.y;
    to = from.towards(to, if goes_there { me.height + walk.climb_reach } else { me.height });
    let is_small = me.height <= walk.climb_small;
    let rays = if is_small { walk.climb_small_rays } else { walk.climb_rays };
    let rise = if is_small { walk.climb_small } else { me.height / rays };
    let feet = this.last_place.y - me.y;
    for ray in 0..rays {
        let height = feet + rise * ray;
        let obstacle = this.world.crossing(from.raised(height), to.raised(height));
        if obstacle != () && obstacle.surface != "ceiling" {
            this.climb.tries = max(this.climb.tries - 1, 0);
            return true;
        }
        if this.world.has_obstacle_between(from.raised(height), to.raised(height)) {
            return true;
        }
    }
    false
}

// Goes up as long as it can.
fn rise() {
    let me = this.me;
    if this.flies {
        if me.vertical_speed > this.values.flight.soar_speed {
            this.press("jump");
        } else {
            this.tap("jump");
        }
    } else if me.vertical_speed >= 0.0 {
        this.press("jump");
    } else if this.has_engine && me.gauge > 0 {
        // The engine starts again once it falls no more.
    } else if !this.has_engine && me.air_jumps < this.borg.movement.air_jump.maximum {
        if !this.before.jump {
            if this.wait < 1 {
                this.wait = this.values.walk.climb_ticks;
                this.press("jump");
            } else {
                this.wait -= 1;
            }
        }
    } else {
        this.step = "land";
        this.climb.has_failed = true;
        this.begin_hops(0);
    }
}
