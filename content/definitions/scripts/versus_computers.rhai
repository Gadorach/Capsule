// A player of the versus chooses the forces of the machine, who has a quarter of the screen like the players.
// In these functions, `this` is the whole screen.

fn computers_update(screen, values, player) {
    let page = values.forces;
    if this.choices[player].part == "aiming" {
        this.computers_aim(screen, values, player);
        return;
    }
    let target = this.places[this.choices[player].aim];
    let part = this.choices[player].part;
    if part == "members" {
        if this.members_update(screen, values, player, target) {
            this.choices[player].part_becomes("force");
        }
        return;
    }
    switch this.choices[player].step {
        "arriving" => {
            this.choices[target].there.between = false;
            this.choices[target].there[part] = true;
            this.choices[player].waits("opening", page.computers.choosing);
        }
        "opening" => if this.choices[player].waited() {
            this.choices[target].doing_opens(part);
            this.choices[player].step = "choosing";
        },
        "choosing" => {
            let answer = if part == "file" {
                this.file_choose(screen, values, player, target)
            } else {
                this.force_choose(screen, values, player, target)
            };
            this.computers_answer(page, answer, player, target);
        }
        "leaving" => if this.choices[player].waited() {
            this.choices[target].there[part] = false;
            if part == "file" {
                this.choices[target].there.between = true;
                this.choices[player].part_becomes("force");
            } else {
                this.computers_again(page, player);
            }
        },
    }
}

// Goes to one of the places of the machine, or back to the one of the player.
fn computers_aim(screen, values, player) {
    let page = values.forces.computers;
    let sounds = values.sounds;
    let own = this.players[player].place;
    switch this.choices[player].step {
        "arriving" => {
            this.choices[player].there.force = false;
            this.choices[player].aim = own;
            this.choices[player].doing_arrives("computers", page.arriving);
        }
        "opening" => if this.choices[player].waited() {
            this.choices[player].doing_opens("computers");
            this.choices[player].step = "choosing";
        },
        "choosing" => {
            let port = this.ports[player];
            let aim = this.choices[player].aim;
            let next = aimed_place(port, aim);
            if next != aim && (next == own || this.is_machine(next)) {
                aim = next;
                this.choices[player].aim = next;
                screen.sound(sounds.move);
            }
            let is_back = port.pressed("cancel");
            if is_back || port.pressed("confirm") || port.pressed("start") {
                if is_back || aim == own {
                    this.choices[player].doing_quits("computers");
                    this.choices[player].waits("leaving", page.leaving);
                    screen.sound(if is_back { sounds.cancel } else { sounds.accept });
                } else {
                    this.computers_start(player, this.places[aim]);
                    screen.sound(sounds.cancel);
                }
            }
        }
        "leaving" => if this.choices[player].waited() {
            this.editor = ();
            this.choices[player].choice_becomes("force");
        },
    }
}

// The place at the left, at the right, over or under another one, with a button that is down.
fn aimed_place(port, place) {
    let row = if port.held("up") { 0 } else if port.held("down") { 2 } else { place & 2 };
    let column = if port.held("left") { 0 } else if port.held("right") { 1 } else { place & 1 };
    row + column
}

fn is_machine(place) {
    this.players[this.places[place]].kind == "computer"
}

// Chooses for a machine, which starts with the file of the player unless its force was chosen already.
fn computers_start(player, target) {
    let had = this.choices[target];
    this.choices[player].before = #{ file: had.file, force: had.force, accepted: had.accepted };
    this.choices[player].doing_accepts("computers");
    let part = "force";
    if !had.accepted.force {
        let file = this.choices[player].file;
        this.choice_takes(target, file, this.first_force(file));
        if this.brought.len() > 1 {
            part = "file";
        }
    }
    this.choices[player].part_becomes(part);
}

fn computers_answer(page, answer, player, target) {
    let part = this.choices[player].part;
    switch answer {
        "accepted" => {
            this.choices[target].doing_accepts(part);
            this.choices[player].waits("leaving", page.leaving);
        }
        "cancelled" => {
            this.choices[target].doing_quits(part);
            if part == "force" && this.brought.len() > 1 {
                this.choices[target].there.between = true;
                this.choices[player].part_becomes("file");
            } else {
                let before = this.choices[player].before;
                this.choice_takes(target, before.file, before.force);
                this.choices[target].accepted = before.accepted;
                this.computers_again(page, player);
            }
        }
        "members" => {
            this.choices[target].doing_quits(part);
            this.choices[target].there.between = true;
            this.choices[player].part_becomes("members");
        }
    }
}

// Lets the player aim at another place.
fn computers_again(page, player) {
    this.choices[player].part = "aiming";
    this.choices[player].waits("opening", page.computers.again);
}

// Changes what a player, which `this` is, does for a machine.
fn part_becomes(part) {
    this.part = part;
    this.step = "arriving";
}
