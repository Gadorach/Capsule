// What some borgs do besides what every unit does.
// In the functions that change it, `this` is the mind.

fn begin_habit() {
    let habits = this.values.habits;
    this.habit = if this.borg_id in habits { habits[this.borg_id] } else { () };
    this.habit_ticks = 0;
    this.is_pressed_again = false;
    this.is_riding = false;
    this.habit_step = "look";
    this.habit_place = this.me.position;
    if this.habit != () && "every" in this.habit {
        this.habit_ticks = this.draw_habit();
    }
}

// A value of its own for this borg, or the usual one.
fn own(name, usual) {
    if this.habit != () && name in this.habit { this.habit[name] } else { usual }
}

fn draw_habit() {
    this.habit.every + this.luck.draw(this.habit.draw)
}

// Presses the button of the habit when its time has come.
fn follow_habit() {
    let habit = this.habit;
    if habit == () {
        return;
    }
    if "charges" in habit {
        this.charge_again_and_again();
        return;
    }
    if "keeps" in habit {
        this.gather_what_it_keeps();
        return;
    }
    if "rides" in habit {
        this.ride_to_target();
        return;
    }
    if "lays" in habit {
        this.lay_and_set_off();
        return;
    }
    if !("button" in habit) {
        return;
    }
    if "every" in habit {
        this.press_from_time_to_time();
    } else {
        let ammunition = this.me.ammunition;
        if habit.button in ammunition && ammunition[habit.button] > 0 {
            this.tap(habit.button);
        }
    }
}

// Holds the button, and lets it go for a tick when the target is ahead.
fn charge_again_and_again() {
    let me = this.me;
    let target = this.target();
    let is_ahead = target != () && abs(angle_between(me.facing, me.position.heading_to(target.position))) <= this.habit.facing;
    if this.was_down(this.habit.charges) && is_ahead && is_free(me) && this.has_gathered(this.habit.charges) {
        return;
    }
    this.press(this.habit.charges);
}

// Gathers for an attack whose effect stays, and again once a blow has ended it.
fn gather_what_it_keeps() {
    let me = this.me;
    switch this.habit_step {
        "look" => {
            this.habit_ticks -= 1;
            if this.habit_ticks < 0 {
                this.habit_step = "gather";
            }
        }
        "gather" => {
            this.press(this.habit.keeps);
            if this.has_gathered(this.habit.keeps) {
                this.habit_step = "let_go";
            }
        }
        "let_go" => {
            if me.role.starts_with(this.habit.keeps + "_charged") {
                this.habit_step = "keep";
            }
        }
        "keep" => {
            if is_hurt(me) {
                this.habit_step = "look";
                this.habit_ticks = this.draw_habit();
            }
        }
    }
}

// Starts an attack that the stick steers when nothing stands before the target, and ends it with the same button.
fn ride_to_target() {
    let me = this.me;
    let habit = this.habit;
    let target = this.target();
    let turn = if target == () { 180.0 } else { abs(angle_between(me.facing, me.position.heading_to(target.position))) };
    if this.is_riding {
        this.habit_ticks -= 1;
        if is_free(me) {
            this.is_riding = false;
        } else if this.habit_ticks < 1 || turn > this.own("behind", 180.0) || target == () && "behind" in habit {
            this.tap(habit.rides);
        }
    } else if target != () && turn <= habit.facing && is_free(me) && me.can(habit.rides) {
        let rise = this.borg.body.centre_height;
        if this.world.wall_between(me.position.raised(rise), target.position.raised(rise)) == () {
            this.press(habit.rides);
            this.is_riding = true;
            this.habit_ticks = habit.ticks;
            this.time_walk();
            this.settle(target.position, target);
        }
    }
}

// Leaves things behind it as it moves near its enemies, then sets them off with the other button.
fn lay_and_set_off() {
    let me = this.me;
    let habit = this.habit;
    let left = me.ammunition[habit.weapon];
    switch this.habit_step {
        "look" => {
            if this.has_enemy_within(habit.within) {
                this.habit_step = "lay";
                this.habit_ticks = habit.ticks;
                this.lay_here();
            }
        }
        "lay" => {
            this.habit_ticks -= 1;
            if left < 1 || this.habit_ticks < 1 {
                this.habit_step = "wait";
                this.habit_ticks = this.draw_habit();
            } else if me.position.distance(this.habit_place) > habit.step && !this.was_down(habit.lays) {
                this.lay_here();
            }
        }
        "wait" => {
            this.habit_ticks -= 1;
            if this.habit_ticks < 1 || this.has_enemy_within(habit.close) {
                this.habit_step = "set_off";
            }
        }
        "set_off" => {
            if left >= this.me.supplies[habit.weapon].maximum {
                this.habit_step = "look";
            } else {
                this.tap(habit.sets_off);
            }
        }
    }
}

fn lay_here() {
    this.press(this.habit.lays);
    this.habit_place = this.me.position;
}

fn has_enemy_within(distance) {
    let me = this.me;
    for unit in this.world.units {
        if unit.team != me.team && me.position.distance(unit.position) <= distance {
            return true;
        }
    }
    false
}

fn press_from_time_to_time() {
    if this.habit_ticks > 0 {
        this.habit_ticks -= 1;
        return;
    }
    let habit = this.habit;
    if habit.waits_for_attacks && (is_attacking(this.me) || this.was_down(habit.button)) {
        return;
    }
    this.press(habit.button);
    let is_double = "again_draw" in habit && !this.is_pressed_again && this.luck.draw(habit.again_draw) == 0;
    this.is_pressed_again = is_double;
    this.habit_ticks = if is_double { habit.again_ticks } else { this.draw_habit() };
}
