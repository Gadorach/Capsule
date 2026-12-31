// What the player can turn on and off: the mods, then the additions of the game.
// In the functions that read or change it, `this` is the choice.

fn new_content_choice(screen) {
    let lines = [];
    for modification in screen.modifications {
        lines.push(#{
            family: "modifications",
            id: modification.id,
            name: modification.name,
            version: modification.version,
            was_on: modification.is_on,
            is_on: modification.is_on,
            requires: modification.requires,
            conflicts: modification.conflicts,
        });
    }
    let additions = screen.definitions("additions");
    for id in additions.ids {
        let addition = additions[id];
        lines.push(#{
            family: "additions",
            id: id,
            name: screen.translate(addition.name),
            version: "",
            was_on: addition.is_on,
            is_on: addition.is_on,
            requires: [],
            conflicts: [],
        });
    }
    #{ lines: lines, line: 0 }
}

fn content_has_changed() {
    this.lines.some(|line| line.is_on != line.was_on)
}

// Everything that is on or off, as the settings of the player keep it.
fn content_choices() {
    let choices = #{ modifications: #{}, additions: #{} };
    for line in this.lines {
        choices[line.family][line.id] = line.is_on;
    }
    choices
}

// Position of a mod, or -1 without any of this name.
fn content_place(id) {
    this.lines.index_of(|line| line.family == "modifications" && line.id == id)
}

// Turns a line on with the mods it needs and without those it refuses, or off with those that need it.
// Tells whether it is possible.
fn content_turn(place, is_on) {
    if is_on && !this.content_is_whole(place) {
        return false;
    }
    let line = this.lines[place];
    if line.is_on == is_on {
        return true;
    }
    this.lines[place].is_on = is_on;
    if line.family != "modifications" {
        return true;
    }
    if is_on {
        for id in line.requires {
            this.content_turn(this.content_place(id), true);
        }
    }
    for (other, index) in this.lines {
        if other.family != "modifications" || index == place {
            continue;
        }
        let must_be_off = if is_on {
            line.conflicts.contains(other.id) || other.conflicts.contains(line.id)
        } else {
            other.requires.contains(line.id)
        };
        if must_be_off {
            this.content_turn(index, false);
        }
    }
    true
}

// Whether everything a line needs is there.
fn content_is_whole(place) {
    for id in this.lines[place].requires {
        let needed = this.content_place(id);
        if needed < 0 || !this.content_is_whole(needed) {
            return false;
        }
    }
    true
}
