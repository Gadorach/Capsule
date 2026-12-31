// How a unit the machine plays fights a borg that hides behind other things.
// The definition of that borg says in its table `siege` which of them to aim at, and where to go.
// In every function, `this` is the mind.

// An enemy that hides takes the place of whatever the unit was asked to do.
fn watch_siege() {
    this.siege = ();
    if !this.orders.besieges {
        return;
    }
    for unit in this.world.units {
        if unit.team != this.me.team && this.siege == () {
            this.siege = unit.extra("siege");
        }
    }
    if this.siege != () {
        this.engagement = "besiege";
    }
}

fn is_besieging() {
    this.siege != ()
}

// The nearest of the things to aim at from the height the unit is at, or nothing.
fn besieged_thing() {
    let me = this.me;
    let siege = this.siege;
    let names = if me.y >= siege.height { siege.high } else { siege.low };
    let nearest = ();
    let least = siege.farthest;
    for thing in this.world.things {
        if thing.team == me.team || !(thing.name in names) {
            continue;
        }
        let distance = me.position.distance(thing.position);
        if distance <= least {
            nearest = thing;
            least = distance;
        }
    }
    nearest
}

// Low, it goes to the middle; high, to the nearest place that is not the one it is in.
fn go_to_siege() {
    let siege = this.siege;
    let from = this.me.position;
    if from.y < siege.height {
        this.destination = place(siege.middle[0], siege.middle[1], siege.middle[2]);
    } else {
        let least = siege.farthest;
        for corner in siege.places {
            let corner = place(corner[0], corner[1], corner[2]);
            let distance = from.distance(corner);
            if distance <= least && distance > siege.nearest {
                this.destination = corner;
                least = distance;
            }
        }
    }
    this.time_walk();
}
