// How a unit the machine plays uses a strong attack: it holds the button while it goes on with the rest.
// In the functions that change it, `this` is the mind.

fn forget_charge() {
    this.charge = #{ attack: (), reach: 0.0, step: "gather", ticks: 0 };
}

// Whether a button is held for a strong attack.
fn is_charging(button) {
    this.charge.attack != () && this.charge.attack.button == button
}

fn begin_charge(attack, reach) {
    this.forget_charge();
    this.charge.attack = attack;
    this.charge.reach = reach;
}

// Holds the button until the attack is ready, then until its target can be reached, and lets it go.
fn follow_charge() {
    let attack = this.charge.attack;
    if attack == () {
        return;
    }
    switch this.charge.step {
        "gather" => {
            this.press(attack.button);
            if this.has_gathered(attack.weapon) && is_free(this.me) {
                this.charge.step = if attack.press == "charged" { "aim" } else { "release" };
            }
        }
        "aim" => {
            if this.can_let_go() {
                this.charge.step = "release";
                if this.borg_id in this.values.charge.repeated_by {
                    this.charge.ticks = this.values.charge.repeat_ticks + this.luck.draw(this.values.charge.repeat_draw);
                }
            } else {
                this.press(attack.button);
            }
        }
        "release" => {
            if !is_attacking(this.me) || this.borg_id in this.values.charge.repeated_by && this.charge.ticks < 1 {
                this.forget_charge();
            } else if this.charge.ticks > 0 {
                this.charge.ticks -= 1;
                this.tap(attack.button);
            }
        }
    }
}

// Whether a weapon has all it needs for its strong attack.
fn has_gathered(weapon) {
    let charges = this.me.memory("charges");
    charges != () && weapon in charges && charges[weapon].gathered >= this.borg.weapons[weapon].charge
}

// Whether the target can be reached now.
fn can_let_go() {
    let me = this.me;
    let target = this.target();
    if !is_free(me) || me.target == () || target == () || !target.is_targetable {
        return false;
    }
    let aim = me.target.target_point;
    if !this.is_besieging() && me.centre.distance(aim) > this.charge.reach {
        return false;
    }
    this.borg_id in this.values.charge.through_walls || this.world.crossing(me.centre, aim) == ()
}

// Whether a unit can start something else.
fn is_free(unit) {
    !is_attacking(unit) && !is_hurt(unit)
}
