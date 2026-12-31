// Who a unit the machine plays fights.
// In the functions that change it, `this` is the mind.

// Chooses again after a while, or when the unit it aims at can no longer be aimed at.
fn watch_target() {
    if this.target_wait < 1 {
        this.choose_target();
        return;
    }
    this.target_wait -= 1;
    let aimed = this.me.target;
    if aimed != () && !aimed.is_targetable {
        this.choose_target();
    }
}

fn choose_target() {
    this.target_wait = this.pick("target_waits");
    let wanted = this.engagement;
    if this.orders.seeks_players && this.luck.draw(this.values.players.chance) == 0 {
        this.target_wait = this.values.players.ticks;
        if wanted != "hunt_marked" {
            wanted = "hunt_players";
        }
    }
    let target = ();
    for unit in this.world.units {
        let fits = switch wanted {
            "hunt_marked" => unit.is_marked,
            "hunt_players" => unit.is_player,
            "hunt_machines" => !unit.is_player,
            _ => false,
        };
        if fits && unit.team != this.me.team && unit.is_targetable {
            target = unit;
        }
    }
    if target == () {
        target = this.nearest_enemy();
    }
    this.target_id = if target == () { () } else { target.id };
    // The place is still chosen around the previous target.
    if this.target_id != this.goal_id {
        this.choose_destination();
    }
    this.goal_id = this.target_id;
    this.aim_wait = 0;
    this.aim();
}

fn nearest_enemy() {
    let me = this.me;
    let nearest = ();
    let least = 0.0;
    for unit in this.world.units {
        if unit.team == me.team || !unit.is_targetable {
            continue;
        }
        let distance = me.position.distance(unit.position);
        if nearest == () || distance <= least {
            nearest = unit;
            least = distance;
        }
    }
    nearest
}

// The unit it fights, or nothing if it has left.
fn target() {
    if this.target_id == () { () } else { this.world.unit(this.target_id) }
}

// Goes through the targets with the button until it aims at the one it wants.
fn aim() {
    this.aim_wait = max(this.aim_wait - 1, 0);
    let aimed = this.me.target;
    if this.target_id == () || aimed == () {
        return;
    }
    let wanted = this.target_id;
    if this.is_besieging() {
        let thing = this.besieged_thing();
        if thing == () {
            return;
        }
        wanted = thing.id;
    }
    if aimed.id == wanted {
        return;
    }
    if this.aim_wait == 0 && !this.before.next_target {
        this.command.next_target = true;
        this.aim_wait = this.values.aim_ticks;
    }
}

// Whether a unit of its team is on the line to the unit it aims at.
fn is_hidden_by_mate() {
    let me = this.me;
    let from = me.centre;
    let to = me.target.target_point;
    for mate in this.world.units {
        if mate.team == me.team && mate.id != me.id && mate.crosses(from, to) {
            return true;
        }
    }
    false
}

// Whether a unit cannot defend itself: it attacks, lands, ends a quick step or lies on the ground.
fn is_open(unit) {
    is_attacking(unit) || unit.stance == "down" || unit.does("land") || unit.does("dash_end")
}
