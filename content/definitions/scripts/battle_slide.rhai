// How what tells of the unit of a player comes with its borg, and goes away with it.
// It comes from outside, or grows from its own middle when it has no way to go.
// In the functions that change it, `this` is the slide, and `unit` is the position of the unit in the battle.

fn new_battle_slide(settings) {
    #{
        settings: settings,
        state: "away",
        tick: 0,
        wait: 0,
        borgs_left: (),
        is_new: false,
    }
}

// Where it is and its height, or nothing when there is nothing to show.
fn slide_follow(screen, unit) {
    let is_defeated = screen.battle.units[unit].is_defeated;
    let is_well = screen.battle.units[unit].is_there && !is_defeated;
    this.is_new = this.state == "away" && is_well;
    if this.is_new {
        this.state = "arriving";
        this.tick = 0;
        this.borgs_left = screen.battle.units[unit].waiting;
    } else if this.state == "there" && !(is_well && this.slide_is_of(screen, unit)) {
        this.state = "leaving";
        this.tick = 0;
        this.wait = if is_defeated { this.settings.patience } else { 0 };
    }
    let share = 0.0;
    if this.wait > 0 {
        this.wait -= 1;
    } else {
        share = this.slide_move();
        if share == () {
            return;
        }
    }
    let far = this.settings.far;
    #{ x: far * share, height: if far == 0.0 { 1.0 - share } else { 1.0 } }
}

// Whether the unit still has the borg that is shown.
fn slide_is_of(screen, unit) {
    this.borgs_left == screen.battle.units[unit].waiting
}

// Share of the way outside.
fn slide_move() {
    if this.state == "arriving" || this.state == "leaving" {
        this.tick += 1;
    }
    let share = this.tick.to_float() / this.settings.ticks;
    if this.state == "arriving" {
        if this.tick >= this.settings.ticks {
            this.state = "there";
        }
        return 1.0 - share;
    }
    if this.state == "leaving" {
        if this.tick >= this.settings.ticks {
            this.state = "away";
            return;
        }
        return share;
    }
    if this.state == "there" {
        return 0.0;
    }
}
