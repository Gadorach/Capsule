// The page of the versus where the players show that they play.
// In these functions, `this` is the whole screen.

fn joining_update(screen, values) {
    let page = values.joining;
    switch this.step {
        "arriving" => {
            this.pages.joining.is_there = true;
            this.jumps = false;
            this.joining_prepare(screen);
            this.step = "going";
        }
        "going" => if this.room.room_goes_to(page.frame) {
            for player in this.back {
                this.players[player].kind = "away";
            }
            this.back = [];
            this.page_opens("joining");
        },
        "choosing" => this.joining_choose(screen, values),
        "leaving" => if this.waited() {
            this.arranges = true;
            this.page_goes("joining", "sides");
        },
    }
}

// Finds what the files allow, those who load none playing with what a player starts with.
fn joining_prepare(screen) {
    if this.files.is_empty() {
        this.brought = [brought_file(screen, ())];
    } else {
        this.brought = this.files;
    }
    let limits = versus_energies(this.brought);
    this.limits = limits;
    for side in 0..2 {
        this.rules.energies[side] = max(min(this.rules.energies[side], limits.most), limits.least);
    }
    this.setup.rules = this.rules;
    this.stages = versus_stages(this.brought, screen.definitions("tables").versus_stages.rows);
}

fn joining_choose(screen, values) {
    let sounds = values.sounds;
    let goes_back = false;
    let goes_on = false;
    for player in 0..4 {
        let is_joined = this.players[player].kind == "joined";
        if !this.players[player].is_connected {
            if is_joined {
                this.players[player].kind = "away";
                screen.sound(sounds.cancel);
            }
            continue;
        }
        let port = this.ports[player];
        if port.pressed("cancel") {
            if is_joined {
                this.players[player].kind = "away";
                screen.sound(sounds.cancel);
            } else {
                goes_back = true;
            }
        } else if port.pressed("confirm") {
            this.devices.devices_spark(player, if is_joined { values.joining.again } else { values.joining.first });
            this.players[player].kind = "joined";
            screen.sound(sounds.accept);
        } else if port.pressed("start") && is_joined {
            goes_on = true;
        }
    }
    let joined = this.players.filter(|player| player.kind == "joined").len();
    let connected = this.players.filter(|player| player.is_connected).len();
    if goes_back {
        screen.sound(sounds.cancel);
        this.pages.joining.is_active = false;
        if this.files.len() < values.most_files {
            this.page_goes("joining", "loading");
        } else {
            this.pages.joining.is_there = false;
            this.ask_to_leave("arriving", this.ports);
        }
    } else if goes_on || joined > 0 && joined == connected {
        screen.sound(sounds.accept);
        this.page_accepts("joining");
        this.waits("leaving", values.joining.leaving);
    }
}

// Puts the controllers that have been seen side by side, the others being out of the way.
fn joining_place(screen, values) {
    if this.pages.joining.is_accepted {
        return;
    }
    let page = values.joining;
    let stands = screen.definitions("tables").versus_stands.rows;
    let count = this.players.filter(|player| player.is_seen).len();
    let rank = 0;
    for player in 0..4 {
        let is_seen = this.players[player].is_seen;
        let x = page.step * (rank - (count - 1) / 2.0);
        let z = stands[player].z + if is_seen { 0.0 } else { page.away };
        this.players[player].figure = #{ place: [x, page.height, z], turns: [0.0, stands[player].turn] };
        if is_seen {
            rank += 1;
        }
    }
}
