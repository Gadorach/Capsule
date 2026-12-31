// The page of the versus where the players choose the energy of each side and the time.
// In these functions, `this` is the whole screen.

fn rules_update(screen, values) {
    let page = values.rules;
    switch this.step {
        "arriving" => {
            this.pages.rules.is_there = true;
            this.rules_open();
            this.setup.rules = this.rules;
            this.waits("going", page.arriving);
        }
        "going" => if this.waited() {
            this.page_opens("rules");
        },
        "choosing" => switch this.rules_change(screen, values) {
            "accepted" => {
                screen.sound(values.sounds.accept);
                this.setup.rules = this.rules;
                this.page_accepts("rules");
                this.step = "leaving";
            }
            "cancelled" => {
                screen.sound(values.sounds.cancel);
                this.pages.rules.is_active = false;
                this.page_goes("rules", "sides");
            }
        },
        "leaving" => this.page_goes("rules", "choice"),
    }
}

// Seconds that a battle lasts, or zero when it has no end.
fn versus_seconds(values) {
    values.rules.times[this.rules.time]
}

// Whether the players can change the rules again while they choose their forces.
fn changes_rules() {
    true
}

// Starts with the first line of the rules.
fn rules_open() {
    this.rule = 0;
    this.holding = 0;
}

// Changes the rules with the buttons of every player who has joined, and tells how it ends.
fn rules_change(screen, values) {
    let page = values.rules;
    let sounds = values.sounds;
    if this.joined_who("up", "held").is_empty() && this.joined_who("down", "held").is_empty() {
        if this.joined_who("left", "held").is_empty() && this.joined_who("right", "held").is_empty() {
            this.holding = 0;
        } else {
            this.holding = min(this.holding + 1, page.longest);
        }
        let step = 0;
        if !this.joined_who("left", "repeated").is_empty() {
            step -= 1;
        }
        if !this.joined_who("right", "repeated").is_empty() {
            step += 1;
        }
        if step != 0 && this.rules_step(page, step) {
            screen.sound(sounds.move);
        }
    } else {
        let count = page.lines;
        let rule = this.rule;
        if !this.joined_who("up", "repeated").is_empty() {
            rule = (rule + count - 1) % count;
        }
        if !this.joined_who("down", "repeated").is_empty() {
            rule = (rule + 1) % count;
        }
        if rule != this.rule {
            this.rule = rule;
            this.holding = 0;
            screen.sound(sounds.move);
        }
    }
    if !this.joined_who("cancel").is_empty() {
        "cancelled"
    } else if !this.joined_who("confirm").is_empty() || !this.joined_who("start").is_empty() {
        "accepted"
    }
}

// Changes the value of the line, faster and faster, and tells whether it has changed.
fn rules_step(page, step) {
    if this.rule >= this.rules.energies.len() {
        let time = min(max(this.rules.time + step, 0), page.times.len() - 1);
        let has_changed = time != this.rules.time;
        this.rules.time = time;
        return has_changed;
    }
    let amount = 0;
    for speed in page.speeds {
        if this.holding >= speed.from {
            amount += speed.adds;
        }
    }
    let before = this.rules.energies[this.rule];
    let after = min(max(before + step * amount, this.limits.least), this.limits.most);
    this.rules.energies[this.rule] = after;
    after != before
}
