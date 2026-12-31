// The player goes on with the campaign, begins another one or plays its battles again.

fn start(screen) {
    let values = screen.values;
    this.saved = screen.saved("campaign");
    this.phase = "arriving";
    this.next = ();
    screen.fade_in(values.arriving_colour, values.fade);
}

fn update(screen) {
    let values = screen.values;
    if this.phase == "arriving" {
        if screen.is_fading {
            return;
        }
        if this.saved == () || "is_begun" in this.saved && !this.saved.is_begun {
            screen.open(values.new_campaign, #{ mode: "new", level: 0, since: screen.clock });
            return;
        }
        this.build_menu(screen, values);
        this.phase = "choosing";
    }
    if this.beat > 0 {
        this.beat += 1;
    }
    switch this.phase {
        "choosing" => if this.menu.choices_are_ready() {
            this.choose(screen, values);
        },
        "chosen" => this.follow_choice(screen, values),
        "levels" => this.choose_level(screen, values),
        "level_chosen" => {
            this.wait -= 1;
            if this.wait <= 0 {
                this.leave(screen, values, this.campaign_at(values, this.level));
            }
        },
        "leaving" => if !screen.is_fading {
            screen.open(this.next.screen, this.next.arguments + #{ since: screen.clock });
            return;
        },
    }
    let is_lit = choice_is_lit(this.beat, this.menu.settings.blink);
    this.menu.choices_show(this.levels == () && is_lit);
    if this.levels != () {
        this.show_levels(values, is_lit);
    }
}

fn build_menu(screen, values) {
    let choices = [];
    for menu in values.menus {
        if this.saved.clears >= menu.clears {
            choices = menu.choices;
        }
    }
    this.menu = new_choice_menu(screen, choices, 0);
    this.layer = this.menu.layer;
    this.wait = 0;
    // Ticks since something was chosen, which make its label blink.
    this.beat = 0;
    this.levels = ();
    this.put_piece(values.hints);
    this.hints = [];
    this.write_hints(screen, values.hints);
}

fn put_piece(part) {
    menu_piece(this.layer, this.menu.settings.scene, part)
}

fn put_still(part) {
    still_piece(this.layer, this.menu.settings.scene, part)
}

// Each choice has as many texts as there are lines.
fn write_hints(screen, hints) {
    for hint in this.hints {
        this.layer.remove(hint);
    }
    this.hints = [];
    let rows = screen.definitions("tables")[hints.table].rows;
    for (place, line) in hints.lines {
        let text = rows[this.menu.choice * hints.lines.len() + line].text;
        let words = this.layer.write("messages", screen.translate(text));
        words.x = place[0];
        words.y = -place[1];
        words.colour = hints.colour;
        words.advance = hints.advance;
        this.hints.push(words);
    }
}

fn choose(screen, values) {
    if screen.pressed("confirm") {
        this.accept(screen, "chosen");
    } else if screen.pressed("cancel") {
        screen.sound(this.menu.settings.sounds.cancel);
        this.leave(screen, values, #{ screen: values.title, arguments: #{} });
    } else if this.menu.choices_move(screen) {
        this.write_hints(screen, values.hints);
    }
}

fn accept(screen, phase) {
    let settings = this.menu.settings;
    screen.sound(settings.sounds.accept);
    this.wait = settings.wait;
    this.beat = 1;
    this.phase = phase;
}

fn follow_choice(screen, values) {
    this.wait -= 1;
    if this.wait > 0 {
        return;
    }
    let act = this.menu.choices[this.menu.choice].act;
    if act == "replay" || (act == "begin" && this.saved.clears > 0) {
        this.beat = 0;
        this.build_levels(values.levels, act);
        this.phase = "levels";
    } else {
        this.leave(screen, values, this.campaign_at(values, 0));
    }
}

// The screen of the choice, and how it has to begin.
fn campaign_at(values, level) {
    switch this.menu.choices[this.menu.choice].act {
        // Going on after the end begins another campaign, from its film.
        "continue" => #{
            screen: if this.saved.is_over { values.new_campaign } else { values.campaign },
            arguments: #{ mode: "continue" },
        },
        "begin" => #{ screen: values.new_campaign, arguments: #{ mode: "again", level: level } },
        "replay" => #{ screen: values.campaign, arguments: #{ mode: "replay", level: level } },
    }
}

fn leave(screen, values, next) {
    this.next = next;
    this.phase = "leaving";
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
}

fn build_levels(levels, act) {
    // A new campaign may be one level harder than the finished ones.
    let count = if act == "begin" { this.saved.clears + 1 } else { this.saved.clears };
    this.level_count = max(1, min(count, levels.count));
    this.level = this.level_count - 1;
    let down = this.put_piece(levels.down);
    down.turn_z = 180.0;
    this.levels = #{
        age: 0,
        panel: this.put_still(levels.panel),
        number: this.put_still(levels.number),
        word: this.put_still(levels.word),
        up: this.put_piece(levels.up),
        down: down,
    };
}

fn choose_level(screen, values) {
    if screen.pressed("confirm") {
        this.accept(screen, "level_chosen");
    } else if screen.pressed("cancel") {
        screen.sound(this.menu.settings.sounds.cancel);
        for part in ["panel", "number", "word", "up", "down"] {
            this.layer.remove(this.levels[part]);
        }
        this.levels = ();
        this.phase = "choosing";
    } else {
        let level = max(0, min(this.level + asked_step(screen), this.level_count - 1));
        if level != this.level {
            this.level = level;
            screen.sound(this.menu.settings.sounds.move);
        }
    }
}

fn show_levels(values, is_lit) {
    this.levels.age += 1;
    let levels = this.levels;
    let settings = this.menu.settings;
    let is_there = levels.age >= settings.appearing;
    levels.panel.frame = min(levels.age - 1, values.levels.panel.opening);
    levels.number.visible = is_there;
    levels.number.frame = this.level + if is_lit { values.levels.count } else { 0 };
    levels.word.visible = is_there;
    levels.word.frame = if is_lit { settings.looks.lit } else { settings.looks.chosen };
    let beat = (levels.age - settings.appearing) % values.levels.beat;
    let shows_arrows = is_there && beat < values.levels.shown;
    levels.up.visible = shows_arrows && this.level > 0;
    levels.down.visible = shows_arrows && this.level < this.level_count - 1;
}
