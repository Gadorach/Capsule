// The borgs of a force, which a player of the versus looks at one under the other.
// In these functions, `this` is the whole screen.

// Shows the borgs of the force of a player, and tells when they are gone.
fn members_update(screen, values, owner, target) {
    let page = values.forces.members;
    let sounds = values.sounds;
    let port = this.ports[owner];
    let count = this.member_count(target);
    switch this.choices[owner].step {
        "arriving" => {
            this.choices[target].there.members = true;
            this.choices[target].member = 0;
            this.choices[target].row = count + page.beyond;
            this.choices[owner].waits("coming", page.arriving);
        }
        "coming" => if port.pressed("cancel") {
            screen.sound(sounds.cancel);
            this.choices[target].there.members = false;
            this.choices[owner].waits("going", page.leaving);
        } else if this.choices[owner].waited() {
            this.choices[target].row -= 1;
            if this.choices[target].row <= this.choices[target].member {
                this.choices[target].row = this.choices[target].member;
                this.choices[target].doing_opens("members");
                this.choices[owner].waits("choosing", page.arriving);
            }
        },
        "choosing" => this.member_choose(screen, values, owner, target),
        "going" => if this.choices[owner].waited() {
            this.choices[target].row += 1;
            return this.choices[target].row >= count + page.beyond;
        },
    }
    false
}

fn member_choose(screen, values, owner, target) {
    let page = values.forces.members;
    let port = this.ports[owner];
    if this.choices[owner].timer <= 0 {
        let member = this.choices[target].member;
        let last = this.member_count(target) - 1;
        let next = min(max(member + held_step(port, "up", "down"), 0), last);
        if next != member {
            this.choices[target].member = next;
            this.choices[target].row = next;
            this.choices[owner].timer = page.ticks;
            screen.sound(values.sounds.move);
        }
    } else {
        this.choices[owner].timer -= 1;
    }
    if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.choices[target].doing_quits("members");
        this.choices[target].there.between = owner != target;
        this.choices[owner].waits("going", page.leaving);
    }
}

fn member_count(player) {
    let choice = this.choices[player];
    this.brought[choice.file].forces[choice.force].units.len()
}
