// The player chooses a mode among those of a menu that are open.

fn start(screen) {
    let values = screen.values;
    // The story of a mode was perhaps the last thing that was played.
    screen.use_own_parts();
    let last = screen.arguments.get("mode");
    this.menu = if last == () { values.menu } else { mode_rules(screen, last).menu };
    this.modes = [];
    let memory = mode_memory(screen);
    let runs = mode_runs(screen, memory);
    let playthrough = mode_playthrough(screen, values.saves);
    for mode in mode_list(screen) {
        let rules = mode_rules(screen, mode);
        if rules.menu != this.menu {
            continue;
        }
        this.modes.push(#{
            mode: mode,
            screen: rules.get("screen"),
            has_campaign: "campaign" in rules,
            name: screen.translate(rules.name),
            story: screen.translate(rules.story),
            known: known_text(screen, memory, runs, mode, rules, playthrough),
            is_open: rules.play <= playthrough,
            has_run: mode in runs,
        });
    }
    this.chosen = max(this.modes.index_of(|entry| entry.mode == last), 0);
    this.port = screen.arguments.get("port") ?? 0;
    // Ticks before what is chosen opens, and what it is.
    this.wait = 0;
    this.next = ();
    this.board = new_mode_board(screen, values.board);
    put_words(this.board.layer, screen.translate(values.menus[this.menu].words), values.heading);
    let choices = this.modes.map(|entry| #{ words: entry.name, is_open: entry.is_open });
    this.list = new_mode_menu(screen, choices, this.chosen, values.list);
    this.told = new_mode_bubble(screen, values.told);
    this.tell();
    screen.fade_in(if last == () { values.arriving_colour } else { [0.0, 0.0, 0.0] }, values.fade);
    screen.music(values.music);
}

// The first controller whose player starts a mode again.
fn extra_port(screen) {
    for port in 0..4 {
        if screen.port(port).pressed("extra") {
            return port;
        }
    }
    0
}

// How far the player has gone in a mode, or what opens it.
fn known_text(screen, memory, runs, mode, rules, playthrough) {
    if rules.play > playthrough {
        return mode_text(screen, "locked", rules.play);
    }
    if "campaign" in rules {
        let kept = screen.saved(mode);
        if kept != () {
            return mode_text(screen, "goes_on", mode_text(screen, "story", kept.clears + 1));
        }
    } else if "screen" in rules {
        return "";
    }
    if mode in runs {
        let place = mode_place(screen, rules, runs[mode].round, 1);
        return `${mode_text(screen, "goes_on", place)}   ${mode_text(screen, "restarts", 0)}`;
    }
    if mode in memory.records {
        mode_text(screen, "record", mode_place(screen, rules, memory.records[mode], 0))
    } else {
        mode_text(screen, "no_record", 0)
    }
}

fn tell() {
    let entry = this.modes[this.list.chosen];
    this.told.bubble_tells(entry.story.split("\n") + [entry.known]);
}

fn update(screen) {
    let values = screen.values;
    if this.wait > 0 {
        this.wait -= 1;
        if this.wait == 0 {
            screen.fade_out([0.0, 0.0, 0.0], values.fade);
            screen.silence(values.fade);
        }
    } else if this.next != () {
        if !screen.is_fading {
            screen.open(this.next.screen, this.next.arguments);
            return;
        }
    } else if !screen.is_fading && this.list.menu_is_ready() {
        this.choose(screen, values);
    }
    this.list.menu_draw();
    this.board.board_draw(this.next == ());
}

fn choose(screen, values) {
    let step = if screen.repeated("down") { 1 } else if screen.repeated("up") { -1 } else { 0 };
    if step != 0 && this.modes.len() > 1 {
        this.list.menu_goes(step);
        this.tell();
        screen.sound(values.sounds.move);
    }
    if screen.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        let selected = values.menus[this.menu].title_choice;
        this.next = #{ screen: values.title, arguments: #{ skips_logos: true, selected: selected } };
        this.wait = 1;
    } else if screen.pressed("extra") && this.modes[this.list.chosen].has_run {
        screen.sound(values.sounds.accept);
        this.next = mode_begins(screen, this.modes[this.list.chosen].mode, extra_port(screen));
        this.wait = values.wait;
        this.list.menu_accepts();
    } else if accepts(screen) {
        let entry = this.modes[this.list.chosen];
        if !entry.is_open {
            screen.sound(values.sounds.refuse);
            return;
        }
        screen.sound(values.sounds.accept);
        this.next = mode_opened(screen, entry, accepting_port(screen));
        this.wait = values.wait;
        this.list.menu_accepts();
    }
}

fn mode_begins(screen, mode, port) {
    #{ screen: mode_common(screen).screens.players, arguments: #{ mode: mode, port: port } }
}

// What a mode opens: a screen of the game, the run that is under way, or a new one.
fn mode_opened(screen, entry, port) {
    if entry.has_campaign {
        screen.replace_part("campaign", entry.mode);
    }
    if entry.screen != () {
        return #{ screen: entry.screen, arguments: #{ port: port } };
    }
    let runs = mode_runs(screen, mode_memory(screen));
    if !(entry.mode in runs) {
        return mode_begins(screen, entry.mode, port);
    }
    let run = runs[entry.mode];
    // Whoever goes on with a run leads it, whatever the controllers were.
    for (own, player) in next_ports(screen, port, run.players.len()) {
        run.players[player].port = own;
    }
    run_goes_on(screen, run)
}
