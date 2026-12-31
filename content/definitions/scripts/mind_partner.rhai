// How a unit the machine plays starts the burst of its team with a partner.
// In the functions that change it, `this` is the mind.

// Looks for a partner, or helps the one it has. A unit with a partner starts no attack until the burst begins.
fn follow_partner() {
    if this.partner_id == () {
        this.find_partner();
        return;
    }
    if this.partner_wait > 0 {
        this.partner_wait -= 1;
        return;
    }
    let partner = this.world.unit(this.partner_id);
    let is_asked = partner != () && partner.is_fighting && partner.burst_call > 0;
    if partner == () || !partner.is_fighting || this.me.is_bursting || this.was_asked && !is_asked {
        this.partner_id = ();
    }
    this.was_asked = is_asked;
    if partner != () && !this.me.is_bursting && !this.before.burst {
        this.command.burst = true;
    }
}

fn find_partner() {
    // Nobody can ask before the gauge of the team is full.
    if this.me.is_bursting || !this.me.burst.is_ready {
        return;
    }
    let mates = this.mates();
    let partner = ();
    if !this.refuses.assist {
        // It answers the first mate that asks.
        for mate in mates {
            if partner == () && mate.id != this.me.id && mate.burst_call > 0 {
                partner = mate;
            }
        }
    }
    // Without any player in the team, the units of the machine do not wait to be asked.
    if partner == () && !this.world.has_player(this.me.team) {
        partner = this.first_partner(mates);
    }
    if partner != () {
        this.partner_id = partner.id;
        this.partner_wait = 1;
        this.was_asked = false;
    }
}

// The units of its team, up to the first one that does not fight yet or any more.
fn mates() {
    let mates = [];
    for unit in this.world.units {
        if unit.team != this.me.team {
            continue;
        }
        if !unit.is_fighting {
            break;
        }
        mates.push(unit);
    }
    mates
}

// A unit that agrees to help chooses the first of the others, which helps even if it does not agree.
fn first_partner(mates) {
    for unit in mates {
        if "assist" in unit.refusals {
            continue;
        }
        let chosen = first_other(mates, unit.id);
        if unit.id == this.me.id {
            return chosen;
        }
        if chosen != () && chosen.id == this.me.id {
            return unit;
        }
    }
}

fn first_other(mates, id) {
    for mate in mates {
        if mate.id != id {
            return mate;
        }
    }
}
