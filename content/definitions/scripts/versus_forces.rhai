// The page of the versus where every player chooses a name, a file, a force and a stage.
// In these functions, `this` is the whole screen.
// `this.choices` has what each player does: each thing to do is `there`, then `active` until it is `accepted`.
// The player who chooses is the `owner`, and the one whose force is chosen is the `target`, which can be a machine.

fn forces_update(screen, values) {
    let page = values.forces;
    switch this.step {
        "arriving" => {
            this.choices_prepare(screen, values);
            this.panels_open(screen, values);
            this.step = "going";
        }
        "going" => if this.room.room_goes_to(page.frame) {
            this.step = "choosing";
        },
        "choosing" => this.choices_update(screen, values),
        "ruling" => if this.waited() {
            this.page_opens("rules");
            this.step = "changing";
        },
        "changing" => switch this.rules_change(screen, values) {
            "accepted" => {
                screen.sound(values.sounds.accept);
                this.setup.rules = this.rules;
                this.choices_follow_rules(values);
                this.rules_leave(page);
            }
            "cancelled" => {
                screen.sound(values.sounds.cancel);
                this.rules = this.setup.rules;
                this.rules_leave(page);
            }
        },
        "ruled" => if this.waited() {
            this.step = "choosing";
        },
    }
}

// Starts with what the players chose the last time.
fn choices_prepare(screen, values) {
    let computer = screen.translate(screen.definitions("tables").computer_name.rows[0].text);
    this.votes = this.stages.map(|stage| 0);
    this.asks_rules = false;
    // The player who chooses the forces of the machine, or nothing.
    this.editor = ();
    this.writes_names = writes_names(screen);
    this.choices = [];
    for player in 0..4 {
        let kept = this.setup.players[player];
        let choice = new_versus_choice(values.forces.names.first_row);
        if this.players[player].kind == "joined" {
            choice.name = kept.name;
            if this.writes_names {
                choice.state = "name";
            } else {
                choice.state = this.choice_after_name();
                choice.doing_accepts("name");
            }
            choice.file = min(kept.file, this.brought.len() - 1);
            let count = this.brought[choice.file].forces.len();
            choice.force = if kept.force != () && kept.force < count { kept.force };
        } else {
            choice.name = computer;
        }
        this.choices.push(choice);
    }
}

fn choices_update(screen, values) {
    for player in 0..4 {
        this.choice_update(screen, values, player);
    }
    if this.choices.all(|choice| choice.state == "ready" || choice.accepted.stage) {
        this.page_goes((), "starting");
    } else if this.asks_rules {
        this.asks_rules = false;
        this.pages.rules.is_there = true;
        this.pages.rules.is_accepted = false;
        this.rules_open();
        this.waits("ruling", values.forces.ruling);
    }
}

fn choice_update(screen, values, player) {
    let page = values.forces;
    let state = this.choices[player].state;
    this.choices[player].has_voted = false;
    switch state {
        "ready" => {
            return;
        }
        "members" => {
            if this.members_update(screen, values, player, player) {
                this.choices[player].choice_becomes("force");
            }
            return;
        }
        "computers" => {
            this.computers_update(screen, values, player);
            return;
        }
    }
    switch this.choices[player].step {
        "arriving" => this.choices[player].doing_arrives(state, page.arriving),
        "opening" => if this.choices[player].waited() {
            this.choices[player].doing_opens(state);
            this.choices[player].step = "choosing";
        },
        "choosing" => switch state {
            "name" => this.name_choose(screen, values, player),
            "file" => this.choice_answers(this.file_choose(screen, values, player, player), page.leaving, player),
            "force" => this.choice_answers(this.force_choose(screen, values, player, player), page.leaving, player),
            "stage" => this.stage_choose(screen, values, player),
        },
        "leaving" => if this.choices[player].waited() {
            this.choices[player].doing_quits(state);
            let next = switch state {
                "force" => "stage",
                "name" => this.choice_after_name(),
                _ => "force",
            };
            this.choices[player].choice_becomes(next);
        },
    }
}

// There is no file to choose when only one is there.
fn chooses_file() {
    this.brought.len() > 1
}

fn choice_after_name() {
    if this.chooses_file() { "file" } else { "force" }
}

// What comes after the answer of a player who chooses a file or a force.
fn choice_answers(answer, leaving, player) {
    let state = this.choices[player].state;
    switch answer {
        "accepted" => {
            this.choices[player].doing_accepts(state);
            this.choices[player].waits("leaving", leaving);
        }
        "cancelled" => {
            let back = if state == "force" && this.chooses_file() { "file" } else { "name" };
            // The first choice stays where nobody writes a name.
            if back != "name" || this.writes_names {
                this.choices[player].doing_quits(state);
                this.choices[player].choice_becomes(back);
            }
        }
        "members" => {
            this.choices[player].doing_quits(state);
            this.choices[player].choice_becomes("members");
        }
        "computers" => {
            this.choices[player].active.force = false;
            this.choices[player].choice_becomes("computers");
            this.editor = player;
        }
    }
}

// Goes to another file while a button is down, and gives the answer of the player.
fn file_choose(screen, values, owner, target) {
    let port = this.ports[owner];
    if this.choices[owner].timer <= 0 {
        let step = held_step(port, "left", "right");
        let count = this.brought.len();
        let file = this.choices[target].file;
        let next = (file + step + count) % count;
        if step != 0 {
            this.choices[target].way = step;
        }
        if next != file {
            this.choice_takes(target, next, this.first_force(next));
            this.choices[owner].timer = values.forces.file_ticks;
            screen.sound(values.sounds.move);
        }
    } else {
        this.choices[owner].timer -= 1;
    }
    file_answer(screen, values.sounds, port)
}

fn file_answer(screen, sounds, port) {
    if port.pressed("cancel") {
        screen.sound(sounds.cancel);
        "cancelled"
    } else if port.pressed("confirm") || port.pressed("start") {
        screen.sound(sounds.accept);
        "accepted"
    }
}

// Goes to another force, and gives the answer of the player.
fn force_choose(screen, values, owner, target) {
    let port = this.ports[owner];
    this.force_move(screen, values.sounds, port, target);
    let other = if owner == target {
        if port.pressed("other") {
            if this.changes_rules() { "rules" } else { "refused" }
        } else if port.pressed("extra") {
            if this.editor == () && this.players.some(|player| player.kind == "computer") { "computers" } else { "refused" }
        }
    };
    let answer = force_answer(port, this.choices[target].force, this.choice_paid(values, target), other);
    answer_sounds(screen, values.sounds, answer);
    this.asks_rules = this.asks_rules || answer == "rules";
    answer
}

// Goes to another stage while a button is down. The player can go on asking for stages once he has asked for one.
fn stage_choose(screen, values, player) {
    let page = values.forces;
    let sounds = values.sounds;
    let port = this.ports[player];
    let stage = this.choices[player].stage;
    if this.choices[player].timer <= 0 {
        let count = this.stages.len();
        let next = (stage + held_step(port, "left", "right") + count) % count;
        if next != stage {
            stage = next;
            this.choices[player].stage = next;
            this.choices[player].timer = page.stage_ticks;
            screen.sound(sounds.move);
        }
    } else {
        this.choices[player].timer -= 1;
    }
    if port.pressed("cancel") {
        screen.sound(sounds.cancel);
        this.choices[player].doing_quits("stage");
        this.choices[player].accepted.stage = false;
        this.choices[player].choice_becomes("force");
    } else if port.pressed("confirm") || port.pressed("start") {
        this.choices[player].accepted.stage = true;
        if this.votes[stage] < page.most_votes {
            this.votes[stage] += 1;
            this.choices[player].has_voted = true;
            screen.sound(sounds.accept);
        }
    }
}

// Leaves the rules. The players go on a little later.
fn rules_leave(page) {
    this.pages.rules.is_there = false;
    this.page_accepts("rules");
    this.waits("ruled", page.ruled);
}

// The players choose their forces again, and the machine loses those that its energy does not pay for.
fn choices_follow_rules(values) {
    for player in 0..4 {
        if !this.choices[player].accepted.force {
            continue;
        }
        if this.players[player].kind == "joined" {
            this.choices[player].there = versus_doings();
            this.choices[player].accepted = versus_doings();
            this.choices[player].active.stage = false;
            this.choices[player].choice_becomes("force");
        } else if this.choices[player].force != () && this.choice_paid(values, player) == 0 {
            this.choices[player].force = ();
        }
    }
}

fn choice_takes(player, file, force) {
    this.choices[player].file = file;
    this.choices[player].force = force;
}

// The first force of a file, or nothing when it has none.
fn first_force(file) {
    if !this.brought[file].forces.is_empty() {
        0
    }
}

// How many borgs of the force of a player its energy pays for.
fn choice_paid(values, player) {
    let choice = this.choices[player];
    if choice.force == () {
        return 0;
    }
    let one = this.players[player];
    let units = this.brought[choice.file].forces[choice.force].units;
    brought_paid(units, this.setup.rules.energies[one.place % 2], values.forces.shares[one.kind])
}

// The way a button that is down goes, or nowhere.
