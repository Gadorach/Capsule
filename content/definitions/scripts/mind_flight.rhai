// How a unit the machine plays moves in the air: quick moves, hops and falls.
// In every function, `this` is the mind.

// Jumps to fly to a place that is far.
fn leap() {
    let me = this.me;
    this.walk_to_destination(this.values.walk_tilt);
    if me.does("jump") || is_air_jumping(me) {
        this.step = "fly";
        this.phase = "begin";
        this.press("jump");
        this.wait = this.luck.draw(this.values.flight.rise_draw) * this.values.flight.rise_step;
    } else if me.does("prepare_jump") {
        this.press("jump");
    } else {
        this.tap("jump");
    }
}

fn fly() {
    if this.wants_to_strike() {
        this.enter("strike");
        return;
    }
    if this.wants_to_shoot() {
        this.shoot_on_the_move();
    }
    let me = this.me;
    if me.grounded {
        this.step = "run";
        this.walk_to_destination(this.values.walk_tilt);
        return;
    }
    let is_boosting = me.stance == "boosting";
    if !this.has_fuel() {
        if this.boosts_with_special {
            this.stop_boost(is_boosting);
        } else {
            this.end_flight();
            this.press("jump");
        }
        return;
    }
    if this.escapes() {
        return;
    }
    if this.is_near_destination(this.values.places.near_flying) {
        if !this.boosts_with_special {
            this.end_flight();
            this.press("jump");
        } else if is_boosting && !this.before.special {
            this.stop_boost(true);
        }
        return;
    }
    switch this.phase {
        // It goes up first.
        "begin" => {
            let height = this.values.flight.rise + this.wait;
            if height <= this.height_over_floor() || me.vertical_speed < 0.0 || me.touches_ceiling {
                this.phase = "push";
                let part = this.borg.movement.gauge.maximum / this.values.flight.gauge_parts;
                this.least_gauge = part * (1 + this.luck.draw(this.values.flight.gauge_parts));
            } else {
                this.walk_to_destination(this.values.walk_tilt);
            }
        }
        // The stick goes full one way, then is let go, until the quick move starts.
        "push" => {
            this.phase = if is_boosting { "boost" } else { "release" };
            this.walk_to_destination(this.values.full_tilt);
            if this.boosts_with_special {
                this.press("special");
            }
        }
        "release" => {
            this.phase = "push";
            if this.boosts_with_special {
                this.walk_to_destination(this.values.walk_tilt);
            }
        }
        "boost" => {
            if !is_boosting {
                this.phase = "push";
            } else {
                if !this.flies && this.has_engine && me.gauge <= this.least_gauge {
                    this.step = "land";
                    this.begin_hops(this.draw_hops());
                }
                if this.way_ahead() != "nothing" {
                    this.step = "land";
                    this.begin_hops(0);
                    return;
                }
                this.walk_to_destination(this.values.full_tilt);
            }
        }
    }
    this.press("jump");
}

fn end_flight() {
    this.step = "land";
    this.begin_hops(this.draw_hops());
    this.walk_to_destination(this.values.walk_tilt);
}

fn stop_boost(is_boosting) {
    if is_boosting {
        this.press("special");
    }
    this.hops = 0;
    this.rest();
}

fn come_down() {
    if this.is_riding {
        this.rest();
        return;
    }
    let me = this.me;
    if this.climb.top.y < me.feet.y {
        this.climb.top = me.feet;
    }
    if this.state == "walk" {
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
    }
    if this.flies {
        if me.grounded || this.height_over_floor() <= this.altitude {
            this.rest();
            this.climb.has_failed = false;
            return;
        }
    } else if me.grounded {
        this.step = "run";
        if this.climb.has_failed && me.y <= this.climb.start + this.values.walk.climb_drop {
            this.find_landing_place();
        }
        this.climb.has_failed = false;
        return;
    }
    if this.hops != 0 {
        this.drive_hop();
    }
    if this.way_ahead() == "nothing" {
        if this.flies {
            return;
        }
        if this.is_near_destination(this.values.places.near) {
            this.lean(this.way, this.values.walk_tilt);
        } else {
            this.walk_to_destination(this.values.walk_tilt);
        }
    } else if !this.climb.has_failed && (me.does("fall") || me.does("boost_end")) {
        this.step = "climb";
    }
}

// Whether the unit will hop as it comes down, which only some ways of moving do.
fn draw_hops() {
    if !this.hops_down {
        return 0;
    }
    this.pick(if this.has_engine { "jumps_with_engine" } else { "jumps_on_foot" })
}

fn begin_hops(count) {
    this.hops = count;
    this.hop.step = "wait";
}

// Goes up and down over the floor for a while.
fn drive_hop() {
    let me = this.me;
    if this.flies {
        this.hops = 0;
        return;
    }
    if me.touches_ceiling || this.has_engine && me.gauge < 1 {
        this.hop.step = "wait";
    }
    if this.hop.step == "wait" && !this.has_room() {
        this.hops = 0;
    } else if this.has_engine {
        this.hop_with_engine();
    } else {
        this.hop_with_jumps();
    }
}

fn hop_with_engine() {
    let flight = this.values.flight;
    let height = this.height_over_floor();
    if this.hop.step == "wait" {
        if height <= flight.hop_engine {
            this.hop.ticks = flight.hop_ticks + this.luck.draw(flight.hop_draw);
            this.turn_hop(this.me.vertical_speed < 0.0);
        }
        return;
    }
    if this.hop.ticks < 1 {
        this.hops = 0;
        return;
    }
    this.hop.ticks -= 1;
    if this.hop.step == "rise" {
        this.press("jump");
        if height >= this.hop.height {
            this.turn_hop(false);
        }
    } else if height <= this.hop.height {
        this.turn_hop(true);
    }
}

// The list has the heights where it stops rising, then as many where it stops falling.
fn turn_hop(rises) {
    let heights = this.tables.lists.hop_heights;
    let half = heights.len() / 2;
    let drawn = this.luck.draw(half);
    this.hop.step = if rises { "rise" } else { "fall" };
    this.hop.height = heights[if rises { drawn } else { half + drawn }];
}

fn hop_with_jumps() {
    let vertical_speed = this.me.vertical_speed;
    switch this.hop.step {
        "wait" => {
            if this.height_over_floor() <= this.values.flight.hop_jump {
                this.press("jump");
                this.hop.step = "rise";
            }
        }
        "rise" => {
            this.press("jump");
            if vertical_speed > 0.0 {
                this.hop.step = "fall";
            }
        }
        "fall" => {
            this.press("jump");
            if vertical_speed < 0.0 {
                this.hop.step = "wait";
                if this.draw_hops() == 0 {
                    this.hops = 0;
                }
            }
        }
    }
}

// A borg that flies keeps its height while it waits.
fn hover() {
    let me = this.me;
    this.timers.idle -= 1;
    let is_low = this.height_over_floor() < this.altitude;
    if this.step == "begin" {
        this.step = if is_low { "rise" } else { "wait" };
        this.wait = this.values.flight.rise_ticks;
        this.lean(this.way, this.values.walk_tilt);
    } else if this.step == "rise" {
        this.wait -= 1;
        if is_low && this.has_room() {
            this.tap("jump");
            if this.wait < 1 && this.timers.idle < 1 {
                this.choose_destination();
                this.begin_walk();
            }
        } else {
            this.step = "wait";
        }
        this.lean(this.way, this.values.walk_tilt);
    } else if this.timers.idle < 1 {
        this.choose_destination();
        this.begin_walk();
    }
}

// The height it keeps changes from time to time.
fn choose_altitude() {
    let above = this.own("above_target", ());
    if above != () {
        let target = this.target();
        if target != () {
            this.altitude = target.y + above;
        }
        return;
    }
    if this.altitude_ticks > 0 {
        this.altitude_ticks -= 1;
        return;
    }
    let flight = this.values.flight;
    this.altitude_ticks = this.own("altitude_ticks", flight.altitude_ticks) + this.luck.draw(flight.altitude_ticks_draw);
    this.altitude = this.usual_altitude + flight.altitude_step * this.luck.draw(flight.altitude_draw);
}
