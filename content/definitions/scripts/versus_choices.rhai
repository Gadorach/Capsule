// What a player does in a quarter of the screen: each thing to do is `there`, then `active` until it is `accepted`.
// In the functions that change it, `this` is what one player does.

fn new_versus_choice(first_row) {
    #{
        state: "ready",
        step: "arriving",
        timer: 0,
        there: versus_doings(),
        active: versus_doings(),
        accepted: versus_doings(),
        name: "",
        // Where the player is among the letters, and which of the last names comes next.
        letters: #{ page: 0, column: 0, row: first_row },
        recent: 0,
        // Which way the last file was, a force drawn at random being nothing.
        file: 0,
        way: 0,
        force: (),
        // The borg the player looks at, and the row that is in the middle.
        member: 0,
        row: 0,
        // The place of the machine the player chooses for, what he does there and what it had before.
        aim: 0,
        part: "aiming",
        before: (),
        // The place of a stage in the list, and whether the player has just asked for it.
        stage: 0,
        has_voted: false,
    }
}

// What a player can do, `between` standing for the time from one thing to another.
fn versus_doings() {
    #{
        name: false,
        file: false,
        force: false,
        members: false,
        computers: false,
        stage: false,
        between: false,
    }
}

fn choice_becomes(state) {
    this.state = state;
    this.step = "arriving";
}

fn doing_arrives(doing, ticks) {
    this.there[doing] = true;
    this.waits("opening", ticks);
}

fn doing_opens(doing) {
    this.active[doing] = true;
    this.accepted[doing] = false;
}

fn doing_accepts(doing) {
    this.active[doing] = false;
    this.accepted[doing] = true;
}

fn doing_quits(doing) {
    this.there[doing] = false;
    this.active[doing] = false;
}

// Goes to another force of the file of the `target`, the one before the first being drawn at random.
// In this function, `this` is the whole screen.
fn force_move(screen, sounds, port, target) {
    let step = repeated_step(port, "left", "right", this.repeat);
    if step == 0 {
        return;
    }
    let count = this.brought[this.choices[target].file].forces.len();
    this.choices[target].force = force_after(this.choices[target].force, step, count);
    if count > 0 {
        screen.sound(sounds.move);
    }
}

// The force `step` places further among `count` ones, the one that is drawn at random coming before the first.
fn force_after(force, step, count) {
    let places = count + 1;
    let next = ((if force == () { 0 } else { force + 1 }) + step + places) % places;
    if next == 0 { () } else { next - 1 }
}

// What a player answers to a force whose first borgs are `paid`, `other` being what other buttons ask for.
fn force_answer(port, force, paid, other) {
    if port.pressed("cancel") {
        "cancelled"
    } else if port.pressed("detail") {
        if force != () { "members" } else { "refused" }
    } else if other != () {
        other
    } else if port.pressed("confirm") || port.pressed("start") {
        if force == () || paid > 0 { "accepted" } else { "refused" }
    }
}

fn answer_sounds(screen, sounds, answer) {
    switch answer {
        () => {}
        "cancelled" => screen.sound(sounds.cancel),
        "refused" => screen.sound(sounds.refuse),
        _ => screen.sound(sounds.accept),
    }
}
