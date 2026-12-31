// The mind of a unit the machine plays.
// In every function `this` is the mind: what it sees, what it asks its unit to do, and what it remembers.
// It does nothing a player could not do: it only tilts the stick and presses the buttons.

fn start() {
    let commander = this.commander;
    if commander == () || !(commander in this.tables.waits) {
        commander = this.values.commander;
    }
    let waits = this.tables.waits[commander];
    let level = min(this.orders.skill, waits.idle.len() - 1);
    // Ticks between two decisions of each kind, one of them being drawn each time.
    this.waits = #{};
    this.timers = #{};
    for kind in waits.keys() {
        this.waits[kind] = waits[kind][level];
        this.timers[kind] = this.wait_for(kind);
    }

    this.engagement = this.orders.engagement;
    // What it never does.
    this.refuses = #{};
    for what in ["shot", "quick_shot", "strike", "quick_strike", "dodge", "assist"] {
        this.refuses[what] = what in this.orders.refusals;
    }
    this.start_place = this.me.position;
    this.last_place = this.me.position;

    let form = this.borg.tactics.form;
    let forms = this.values.forms;
    this.flies = form in forms.fly;
    this.boosts_with_special = form in forms.boost_with_special;
    this.turns_to_shoot = form in forms.turn_to_shoot;
    this.hops_down = form in forms.hop;
    this.goes_behind = form in forms.go_behind;
    this.motion = "usual";
    for motion in ["plane", "floater", "turret", "bomber", "giant"] {
        if form in forms[motion] {
            this.motion = motion;
        }
    }
    // A borg without the flight of a plane is played as the ones that walk.
    if this.motion == "plane" && !this.me.can("fly") {
        this.motion = "usual";
    }
    this.places = if form in forms.go_around { "places_around" } else { "places" };
    this.has_engine = this.borg.movement.boost.until_empty;
    this.attacks = this.known_attacks();

    // What it is doing.
    this.state = "decide";
    this.step = "begin";
    this.phase = "begin";
    this.wait = 0;
    // Direction it sees, and turn of the stick from there, or nothing.
    this.view = this.me.facing;
    this.way = ();
    this.dodge_way = ();
    // Tilt of the stick of a plane, to its left and ahead.
    this.side = 0.0;
    this.ahead = 0.0;
    this.stays_down = false;

    // Where to go and what to aim at against an enemy that hides, or nothing.
    this.siege = ();

    // Who it fights, and who its destination is chosen for.
    this.target_id = ();
    this.goal_id = ();
    this.target_wait = 0;
    this.aim_wait = 0;

    // Who it starts the burst of its team with.
    this.partner_id = ();
    this.partner_wait = 0;
    this.was_asked = false;

    // Where it goes.
    this.destination = this.me.position;
    this.saved_destination = this.me.position;
    this.walk_ticks = 0;
    this.landing_ticks = 0;
    this.clock = this.luck.draw(this.values.walk.leap_ticks);
    this.wall = 0;
    this.climb = #{ tries: 0, start: 0.0, top: this.me.position, is_steep: false, has_failed: false };
    this.hops = 0;
    this.hop = #{ step: "wait", ticks: 0, height: 0.0 };
    this.least_gauge = 0.0;
    this.begin_habit();
    this.usual_altitude = this.own("altitude", this.values.flight.altitude);
    this.turns_to_shoot = this.own("turns_to_shoot", this.turns_to_shoot);
    this.altitude = this.usual_altitude;
    this.altitude_ticks = 0;

    // Its last attack, how a shot goes on while the unit moves, and the strong attack it prepares.
    this.attack = if this.attacks.is_empty() { () } else { this.attacks[0] };
    this.shot_step = "press";
    this.shot_ticks = 0;
    this.forget_charge();

    this.choose_target();
    this.timers.idle = this.luck.draw(this.values.first_idle);
}

fn update() {
    this.clock += 1;
    this.watch_siege();
    this.look();
    this.wake_up();
    this.aim();
    if this.partner_id == () {
        this.watch_target();
    }
    this.follow_partner();
    if this.flies || this.motion == "plane" || this.motion == "floater" {
        this.choose_altitude();
    }
    switch this.motion {
        "plane" | "floater" => this.fly_on(),
        "turret" => this.guard_place(),
        "bomber" => this.go_over_target(),
        "giant" => this.march(),
        _ => this.act(),
    }
    this.follow_charge();
    this.follow_habit();
    this.last_place = this.me.position;
}

// What the borgs that walk, jump and hover do.
fn act() {
    if this.state != "hurt" && is_hurt(this.me) {
        this.fall();
    }
    if this.state != "walk" && this.state != "walk_and_shoot" {
        this.landing_ticks = 0;
    }
    switch this.state {
        "decide" => this.decide(),
        "walk" | "walk_and_shoot" => this.walk(),
        "shoot" => this.shoot(),
        "strike" => this.strike(),
        "dodge" => this.dodge(),
        "dodge_in_air" => this.dodge_in_air(),
        "hurt" => this.recover(),
    }
}

// Changes what the unit does.
fn enter(state) {
    this.state = state;
    this.step = "begin";
    this.phase = "begin";
}

// Ends what the unit does: it waits a little before the next move.
fn rest() {
    this.enter("decide");
    this.timers.idle = this.wait_for("idle");
}

// A unit that waits starts to fight when it is hit or when an enemy comes.
fn wake_up() {
    if this.engagement != "wait" {
        return;
    }
    let me = this.me;
    let is_woken = me.was_hit;
    for unit in this.world.units {
        if unit.team != me.team && me.position.distance(unit.position) <= this.values.alarm_distance {
            is_woken = true;
        }
    }
    if is_woken {
        this.engagement = "fight";
    }
}

// Nothing is under way: the unit dodges, attacks, or leaves for another place after a while.
fn decide() {
    let me = this.me;
    this.wall = 0;
    if this.engagement == "hold_high" && me.y <= this.start_place.y - this.values.hold_drop {
        this.engagement = "fight";
    }
    if this.is_riding {
        this.choose_destination();
        this.begin_walk();
    } else if this.escapes() {
        // It dodges.
    } else if this.wants_to_strike() {
        this.enter("strike");
    } else if this.wants_to_shoot() {
        this.enter("shoot");
    } else if this.engagement == "hold_still" {
        // It never moves.
    } else if this.flies {
        this.hover();
    } else if me.grounded {
        if this.timers.idle < 1 {
            this.choose_destination();
            this.begin_walk();
        } else {
            this.timers.idle -= 1;
        }
    } else {
        if this.step == "begin" {
            this.step = "fall";
            this.begin_hops(min(this.draw_hops(), 1));
        } else if this.hops != 0 {
            this.drive_hop();
        }
        this.lean(this.way, this.values.walk_tilt);
    }
}

// Whether a decision of a kind is due. If so, the wait before the next one is drawn.
fn is_due(kind) {
    if this.timers[kind] < 1 {
        this.timers[kind] = this.wait_for(kind);
        true
    } else {
        this.pass_time(kind);
        false
    }
}

// The attacks come twice as fast during a burst.
fn pass_time(kind) {
    this.timers[kind] -= if this.me.is_bursting && kind != "dodge" { 2 } else { 1 };
}

fn wait_for(kind) {
    let row = this.waits[kind];
    row[this.luck.draw(row.len())]
}

// One value of a list of the disc.
fn pick(list) {
    let values = this.tables.lists[list];
    values[this.luck.draw(values.len())]
}

// One direction of a list of the disc, in degrees.
fn pick_direction(list) {
    this.pick(list) * 360.0 / this.values.places.full_turn
}

// Whether the unit stays where it is and does not go to its enemies.
fn holds_its_place() {
    switch this.engagement {
        "hold" | "hold_high" | "hold_still" => true,
        _ => false,
    }
}

// Turns the view of the unit to what it aims at, as the one of a player does.
fn look() {
    let aimed = this.me.target;
    if aimed != () {
        let limit = this.values.view.turn_limit;
        let turn = this.from_view(this.me.position.heading_to(aimed.position));
        this.view += min(max(turn, -limit), limit) * this.values.view.follow;
    }
    this.command.heading = this.view;
}

// Turn of the stick from the view that leads to a direction of the stage.
fn from_view(heading) {
    angle_between(this.view, heading)
}

// Tilts the stick to a direction, if there is one. It is a turn from the view.
fn lean(way, tilt) {
    if way != () {
        this.command.steer(this.view + way, tilt);
    }
}

// Holds a button down.
fn press(button) {
    switch button {
        "attack" => { this.command.attack = true; }
        "special" => { this.command.special = true; }
        "jump" => { this.command.jump = true; }
    }
}

// Presses a button again and again: it is up every other tick.
fn tap(button) {
    if !this.was_down(button) {
        this.press(button);
    }
}

// Whether the unit held a button a tick ago.
fn was_down(button) {
    switch button {
        "attack" => this.before.attack,
        "special" => this.before.special,
        "jump" => this.before.jump,
    }
}

fn is_attacking(unit) {
    unit.upper_action != "" || attacks_with_whole_body(unit)
}

fn attacks_with_whole_body(unit) {
    switch unit.stance {
        "shooting" | "striking" | "attacking" => true,
        _ => false,
    }
}

fn is_hurt(unit) {
    switch unit.stance {
        "hurt" | "down" => true,
        _ => false,
    }
}
