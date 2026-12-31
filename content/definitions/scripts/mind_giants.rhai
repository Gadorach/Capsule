// How the machine plays the borgs that stay where they are, that follow their target, or that only walk.
// In every function, `this` is the mind.

// It turns to its target, and shoots or strikes.
fn guard_place() {
    if this.me.target != () {
        this.lean(this.from_view(this.me.position.heading_to(this.me.target.target_point)), this.values.walk_tilt);
    }
    switch this.state {
        "decide" => {
            if this.wants_to_strike() {
                this.enter("strike");
            } else if this.wants_to_shoot() {
                this.enter("shoot");
            }
        }
        "shoot" => this.shoot(),
        "strike" => this.strike(),
        _ => this.rest(),
    }
}

// It goes over its target, and uses its special attack again and again once it is there.
fn go_over_target() {
    let me = this.me;
    let goal = if this.goal_id == () { () } else { this.world.unit(this.goal_id) };
    if goal != () {
        this.destination = goal.position;
        if goal.y <= me.y && me.position.distance(goal.position) <= this.values.over_target {
            this.tap("special");
        }
    }
    this.walk_to_destination(this.values.walk_tilt);
}

// It walks straight to its destination, and shoots.
fn march() {
    switch this.state {
        "decide" => {
            if this.timers.idle < 1 {
                this.choose_destination();
                this.begin_walk();
            } else {
                this.timers.idle -= 1;
            }
            if this.wants_to_shoot() {
                this.enter("shoot");
            }
        }
        "walk" | "walk_and_shoot" => this.march_on(),
        "shoot" => this.shoot(),
        _ => this.rest(),
    }
}

fn march_on() {
    if !this.may_shoot_on() {
        return;
    }
    this.walk_ticks = max(this.walk_ticks - 1, 0);
    let has_arrived = this.walk_ticks == 0 || this.is_near_destination(this.values.places.near);
    if this.state == "walk" {
        if has_arrived {
            this.rest();
            return;
        }
        if this.wants_to_shoot() {
            this.shoot_on_the_move();
        }
    } else if has_arrived {
        this.choose_destination();
    }
    this.walk_to_destination(this.values.walk_tilt);
}
