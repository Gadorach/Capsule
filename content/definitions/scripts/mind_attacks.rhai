// How a unit the machine plays attacks.
// In the functions that change it, `this` is the mind.

// The attacks of the borg for its enemies.
fn known_attacks() {
    let known = [];
    let weapons = this.borg.weapons;
    for name in this.borg.tactics.attacks.keys() {
        let tactics = this.borg.tactics.attacks[name];
        if !(name in this.values.attacks) || tactics.aim != "enemy" {
            continue;
        }
        let roles = this.values.attacks[name];
        let weapon = weapons[roles.weapon];
        let is_charged = tactics.press == "charged" || tactics.press == "charged_at_once";
        let is_usable = if is_charged { weapon != () && "charge" in weapon } else { weapon == () || weapon.is_usable };
        if !is_usable {
            continue;
        }
        known.push(#{
            weapon: roles.weapon,
            button: roles.button,
            is_charged: is_charged,
            // On the ground, on the move and in the air: whether an action does it, and the chances it is chosen.
            is_done: [this.can_one_of(roles.still), this.can_one_of(roles.moving), this.can_one_of(roles.in_air)],
            odds: [tactics.odds.still, tactics.odds.moving, tactics.odds.in_air],
            kind: tactics.kind,
            press: tactics.press,
            reach: tactics.reach,
        });
    }
    known
}

fn can_one_of(roles) {
    for role in roles {
        if this.me.can(role) {
            return true;
        }
    }
    false
}

// Whether the unit has a chance to shoot now. It has then chosen how.
fn wants_to_shoot() {
    let me = this.me;
    if this.engagement == "wait" || this.refuses.shot || is_attacking(me) || me.target == () || this.partner_id != () {
        return false;
    }
    let target = this.target();
    let wants = !this.refuses.quick_shot && this.is_due("quick_shot") && target != () && is_open(target);
    if this.is_due("shot") {
        wants = true;
    }
    if !wants || !this.is_besieging() && (target == () || !target.is_targetable || this.is_hidden_by_mate()) {
        return false;
    }
    let aim = me.target.target_point;
    let eyes = if aim.y <= me.y { me.position.raised(me.height) } else { me.position };
    if this.luck.draw(this.values.attack.blind_shot) != 0 && this.world.crossing(eyes, aim) != () {
        return false;
    }
    let motion = if !me.grounded { 2 } else if me.stance == "running" { 1 } else { 0 };
    this.choose_attack("shot", motion, me.centre.distance(aim))
}

// Whether the unit has a chance to strike now. It has then chosen how, and who.
fn wants_to_strike() {
    let me = this.me;
    if this.holds_its_place() || this.engagement == "wait" || this.refuses.strike || is_attacking(me) {
        return false;
    }
    if me.target == () || this.partner_id != () {
        return false;
    }
    let target = ();
    let wants = false;
    if !this.refuses.quick_strike && this.is_due("quick_strike") {
        target = this.nearest_enemy();
        wants = target != () && is_open(target);
    }
    if this.is_due("strike") {
        target = this.nearest_enemy();
        wants = true;
    }
    // A unit that lies on the ground cannot be struck.
    if !wants || target == () || !this.is_besieging() && (target.does("downed") || this.is_hidden_by_mate()) {
        return false;
    }
    if this.luck.draw(this.values.attack.blind_strike) != 0 && this.world.crossing(me.centre, target.centre) != () {
        return false;
    }
    let motion = if !me.grounded { 2 } else if me.stance == "stepping" { 1 } else { 0 };
    if !this.choose_attack("strike", motion, me.position.distance(target.position)) {
        return false;
    }
    this.target_id = target.id;
    this.aim_wait = 0;
    this.aim();
    true
}

// Draws one of the attacks of a kind that can reach the target. Tells whether it can be done now.
fn choose_attack(kind, motion, distance) {
    let is_near = this.is_near_target();
    let ammunition = this.me.ammunition;
    let possible = [];
    let sum = 0;
    for attack in this.attacks {
        let odds = attack.odds[motion];
        if attack.kind != kind || odds == 0 || !attack.is_done[motion] || this.is_charging(attack.button) {
            continue;
        }
        if !attack.is_charged {
            // The same button strikes when the target is near, and shoots when it is not.
            if attack.button == "attack" && is_near != (kind == "strike") {
                continue;
            }
            if attack.weapon in ammunition && ammunition[attack.weapon] < 1 {
                continue;
            }
        }
        // The unit has the time to come closer while it gathers.
        let comes_closer = attack.press == "charged" || attack.press == "charged_at_once" && kind == "shot";
        let reaches_all = kind == "shot" && this.is_besieging();
        if !comes_closer && !reaches_all && distance > this.reach_of(attack, motion) {
            continue;
        }
        possible.push(#{ attack: attack, odds: odds });
        sum += odds;
    }
    if this.is_up_close(kind) && possible.some(|choice| is_plain_shot(choice)) {
        possible.retain(|choice| choice.attack.is_charged || is_plain_shot(choice));
        sum = possible.reduce(|sum, choice| sum + choice.odds, 0);
    }
    if sum == 0 {
        return false;
    }
    let most = this.values.attack.odds;
    let share = most / min(sum, most);
    let drawn = this.luck.draw(most) + 1;
    for choice in possible {
        drawn -= choice.odds * share;
        if drawn <= 0 {
            if choice.attack.is_charged {
                this.begin_charge(choice.attack, this.reach_of(choice.attack, motion));
                return false;
            }
            this.attack = choice.attack;
            return true;
        }
    }
    false
}

// Whether the unit is so close to its target that it uses nothing but its shot.
fn is_up_close(kind) {
    kind == "shot" && this.borg_id in this.values.attack.shoots_up_close
        && this.me.position.flat_distance(this.me.target.target_point) <= this.values.attack.up_close
}

fn is_plain_shot(choice) {
    choice.attack.weapon == "shot" && !choice.attack.is_charged
}

// Distance an attack is used from: the strikes have the ranges of the borg.
fn reach_of(attack, motion) {
    if attack.kind == "shot" {
        return attack.reach;
    }
    let name = if attack.weapon == "shot" { "rush" } else { attack.weapon };
    if this.me.stance == "boosting" {
        name += "_in_boost";
    } else if motion == 2 {
        name += "_in_air";
    }
    this.borg.ranges[name]
}

// Whether the target is so near that the attack button strikes.
fn is_near_target() {
    let me = this.me;
    let ranges = this.borg.ranges;
    let range = if me.stance == "boosting" {
        ranges.near_in_boost
    } else if me.grounded {
        ranges.near
    } else {
        ranges.near_in_air
    };
    me.target != () && me.target_gap <= range
}

// Stops to shoot.
fn shoot() {
    let me = this.me;
    if !me.grounded && me.y - this.world.floor(me.position, 0.0) < this.values.attack.hover {
        this.press("jump");
    }
    let is_ready = true;
    if this.turns_to_shoot {
        let target = this.target();
        if target == () {
            if !is_attacking(me) {
                this.rest();
                return;
            }
        } else {
            let way = me.position.heading_to(target.position);
            is_ready = abs(angle_between(me.facing, way)) <= this.values.attack.facing;
            this.way = this.from_view(way);
            this.lean(this.way, this.values.walk_tilt);
        }
    }
    switch this.step {
        "begin" => {
            this.wait = this.values.attack.press_ticks;
            this.step = if this.turns_to_shoot { "turn" } else { "press" };
        }
        "turn" => {
            if is_ready || this.wait < 1 {
                this.step = "press";
                this.wait = this.values.attack.press_ticks;
            } else {
                this.wait -= 1;
            }
        }
        "press" => {
            if this.wait < 1 {
                this.step = "end";
                return;
            }
            this.wait -= 1;
            this.tap(this.attack.button);
            if is_attacking(me) {
                this.step = "repeat";
                let ticks = this.values.attack.repeat_ticks + this.luck.draw(this.values.attack.repeat_draw);
                this.shot_ticks = this.own("repeat_ticks", ticks);
            }
        }
        "repeat" | "end" => {
            if !is_attacking(me) {
                if !this.escapes() {
                    this.rest();
                }
            } else if this.step == "repeat" && !this.repeats_shot() {
                this.step = "end";
            }
        }
    }
}

// Presses the button again if the attack goes on with it, for some time and as long as there is ammunition.
fn repeats_shot() {
    let me = this.me;
    if this.attack.press != "repeated" || me.target == () || this.shot_ticks < 1 {
        return false;
    }
    let ammunition = me.ammunition;
    if this.attack.weapon in ammunition && ammunition[this.attack.weapon] < 1 {
        return false;
    }
    this.shot_ticks -= 1;
    this.tap(this.attack.button);
    true
}

fn shoot_on_the_move() {
    this.state = "walk_and_shoot";
    this.shot_step = "press";
}

// Shoots while the unit goes on with what it does. Tells whether it can go on.
fn may_shoot_on() {
    if this.state != "walk_and_shoot" {
        return true;
    }
    if this.turns_to_shoot {
        this.enter("shoot");
        return false;
    }
    let shoots = is_attacking(this.me);
    switch this.shot_step {
        "press" | "release" => {
            if shoots {
                this.shot_step = "repeat";
                let attack = this.values.attack;
                let ticks = attack.repeat_ticks_moving + this.luck.draw(attack.repeat_draw_moving);
                this.shot_ticks = this.own("repeat_ticks", ticks);
            } else if this.shot_step == "press" {
                this.press(this.attack.button);
                this.shot_step = "release";
            } else {
                this.shot_step = "press";
            }
        }
        "repeat" => {
            if !shoots {
                this.state = "walk";
            } else if !this.repeats_shot() {
                this.shot_step = "end";
            }
        }
        "end" => {
            if !shoots {
                this.state = "walk";
            }
        }
    }
    true
}

// Strikes the target: from the ground it jumps first if the target is higher.
fn strike() {
    let me = this.me;
    let ammunition = me.ammunition;
    if this.attack.weapon in ammunition && ammunition[this.attack.weapon] < 1 {
        this.rest();
        return;
    }
    if this.step == "begin" {
        let can_jump = me.grounded && me.stance != "stepping" && !me.does("land");
        this.step = if can_jump && this.should_jump_to_strike() { "jump" } else { "ready" };
    }
    if this.step == "jump" && me.grounded {
        this.tap("jump");
        return;
    }
    if this.step == "jump" || this.step == "ready" {
        this.begin_strike(!me.grounded);
    }
    if this.phase == "air" {
        this.strike_in_air();
    } else {
        this.strike_on_ground();
    }
}

fn begin_strike(is_flying) {
    this.phase = if is_flying { "air" } else { "ground" };
    this.step = "press";
    this.wait = this.values.attack.strike_ticks;
}

fn should_jump_to_strike() {
    if this.holds_its_place() {
        return false;
    }
    let target = this.nearest_enemy();
    if target == () {
        return false;
    }
    !target.grounded || this.me.y + this.me.height <= target.y || this.pick("strike_jumps") != 0
}

fn strike_on_ground() {
    let me = this.me;
    if this.step == "press" {
        this.press_strike();
        return;
    }
    if !me.grounded {
        this.phase = "air";
    }
    if is_attacking(me) {
        this.go_on_striking();
        return;
    }
    // It often leaves with a quick step, back or to a side.
    if this.luck.draw(2) == 1 {
        this.rest();
        return;
    }
    this.dodge_way = if this.luck.draw(2) == 1 { 180.0 } else if this.luck.draw(2) == 1 { -90.0 } else { 90.0 };
    this.enter("dodge");
}

fn strike_in_air() {
    let me = this.me;
    this.press("jump");
    switch this.step {
        "press" => this.press_strike(),
        "strike" => {
            if me.does("land") {
                this.step = "land";
            } else if is_attacking(me) {
                this.go_on_striking();
            } else if this.height_over_floor() > me.height / 2.0 {
                this.rest();
            } else {
                this.step = "land";
            }
        }
        "land" => {
            let target = this.nearest_enemy();
            if target == () || me.position.distance(target.position) > this.values.attack.next_strike {
                this.rest();
            } else {
                this.begin_strike(false);
            }
        }
    }
}

// Presses the button until the attack starts. When the target has gone too far, no attack does.
fn press_strike() {
    if is_attacking(this.me) {
        this.step = "strike";
        this.wait = 0;
    } else if this.wait < 1 {
        this.rest();
    } else {
        this.wait -= 1;
        this.tap(this.attack.button);
    }
}

// Strikes again for a while after each hit.
fn go_on_striking() {
    for victim in this.me.victims {
        if victim.team != this.me.team && victim.health > 0.0 {
            this.wait = this.values.attack.combo_ticks;
        }
    }
    if this.wait > 0 {
        this.wait -= 1;
        this.tap(this.attack.button);
    }
}
