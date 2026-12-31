// The players go from one territory to the other, look at who holds it, and attack those that are next to theirs.
// `this` holds the run, the map with its strips and its bubble, and what happens next.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    this.run = run;
    mode_is_told(screen, run);
    this.next = ();
    this.is_over = conquest_is_over(run.conquest);
    if !this.is_over {
        mode_run_kept(screen, run);
    }
    let story = screen.definitions("screens").campaign.values;
    this.names = story.strips.name;
    let map = story.map;
    map.camera.zones = [];
    map.camera.zones.pad(values.view.zones, values.view);
    this.map = new_campaign_map(screen, map);
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with(story.strips.scene);
    layer.has_haze = false;
    layer.sorted = true;
    let strips = story.strips;
    strips.buttons.pages = values.pages;
    this.strips = new_campaign_strips(strips, layer);
    this.energy = squad_energy(screen, run.players[0].squad);
    this.told = new_mode_bubble(screen, values.told);
    this.put_counts(screen, layer, values.counts);
    this.open = territories_open(screen, run);
    this.progress = this.map_progress(screen);
    this.map.board = this.map_board(screen, map.places.len());
    this.map.map_start(this.progress, false);
    this.tell(screen, values.told);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

// What the map shows: every place, from the next territory that can be attacked, or from where the players begin.
fn map_progress(screen) {
    let looks = screen.values.looks;
    let home = mode_rules(screen, this.run.mode).conquest.home;
    let conquest = this.run.conquest;
    let first = this.first_place(screen, home);
    let progress = #{ place: first, previous: home, home: home, replay: (), arena: (), open: [home], looks: #{} };
    progress.looks[home.to_string()] = looks.taken;
    for (territory, position) in conquest.territories {
        progress.open.push(territory.place);
        progress.looks[territory.place.to_string()] = if territory.is_taken {
            looks.taken
        } else if territory.is_guarded {
            looks.guarded
        } else if this.open.contains(position) {
            looks.open
        } else {
            looks.far
        };
    }
    progress
}

// The last territory that was attacked when it can still be, or the weakest one of those that can.
fn first_place(screen, home) {
    let conquest = this.run.conquest;
    if this.is_over {
        return home;
    }
    let weakest = ();
    for position in this.open {
        if position == conquest.target {
            return conquest.territories[position].place;
        }
        let energy = squad_energy(screen, conquest.territories[position].squad);
        if weakest == () || energy < weakest.energy {
            weakest = #{ energy: energy, place: conquest.territories[position].place };
        }
    }
    weakest.place
}

// The signs over the places: the one who holds a territory, and how hard it is when it can be attacked.
fn map_board(screen, count) {
    let values = screen.values;
    let commanders = mode_rules(screen, this.run.mode).conquest.commanders;
    let board = [];
    board.pad(count, #{ missions: [], titles: [], stars: [], marks: 0, is_chaotic: false });
    for (territory, position) in this.run.conquest.territories {
        if territory.is_taken {
            continue;
        }
        // The commanders are in the order of their signs, after the one of the player.
        let mark = if territory.is_guarded { values.guard_mark } else { commanders.index_of(territory.commander) + 1 };
        board[territory.place].marks = 1 << mark;
        if this.open.contains(position) {
            board[territory.place].stars.push(if territory.is_guarded { values.stars.guarded } else { values.stars.held });
        }
    }
    board
}

// The territories that are taken and the battles that can still be lost.
fn put_counts(screen, layer, settings) {
    let conquest = this.run.conquest;
    let numbers = #{
        taken: [this.run.round, conquest.territories.len()],
        chances: [conquest.chances],
    };
    for (row, index) in settings.rows {
        let words = screen.translate(row.words);
        for (number, place) in numbers[row.value] {
            words.replace(`{${place}}`, number.to_string());
        }
        let letter = layer.held(settings.hold).letter(settings.style, words.to_upper());
        letter.size = settings.size;
        letter.place(settings.side, settings.height + settings.step * index, settings.depth);
        letter.red = settings.colour[0];
        letter.green = settings.colour[1];
        letter.blue = settings.colour[2];
    }
}

// Who holds the place under the cursor, how strong they are, and what it gives.
fn tell(screen, settings) {
    this.told.bubble_tells(this.told_lines(screen, settings).map(|line| line.to_string()));
}

fn told_lines(screen, settings) {
    let conquest = this.run.conquest;
    if this.is_over {
        return [screen.translate(if conquest_is_won(conquest) { settings.won } else { settings.lost })];
    }
    let position = territory_at(conquest, this.progress.place);
    if position == () {
        return [screen.translate(settings.own), screen.translate(settings.home)];
    }
    let territory = conquest.territories[position];
    let gift = screen.translate(mode_rules(screen, this.run.mode).conquest.gifts[territory.gift].told);
    gift.replace("{0}", territory.name);
    if territory.is_taken {
        return [screen.translate(settings.own), gift];
    }
    if !this.open.contains(position) {
        return [territory.name, screen.translate(settings.far), gift];
    }
    let strength = screen.translate(settings.strength);
    strength.replace("{0}", squad_energy(screen, territory.squad).to_string());
    strength.replace("{1}", (holders_level(screen, this.run) + 1).to_string());
    [territory.name, strength, gift]
}

fn update(screen) {
    let values = screen.values;
    if this.next == () {
        if !screen.is_fading {
            this.choose(screen, values);
        }
    } else if !screen.is_fading {
        this.goes_on(screen);
        return;
    }
    let names = this.names;
    let page = if this.next != () { () } else { "map" };
    this.strips.strips_update(names.places[this.progress.place], this.energy, page, false, false);
    this.map.map_update(screen, this.progress);
}

fn choose(screen, values) {
    let port = screen.port(choosing_port(screen, this.run.players[0].port));
    if this.is_over {
        if accepts(port) || port.pressed("cancel") {
            screen.sound(values.sounds.accept);
            this.leave(screen, values, "ending");
        }
        return;
    }
    // The ways of a place are in this order.
    for (way, direction) in ["down", "up", "right", "left"] {
        if port.pressed(way) {
            let place = this.map.map_next_place(this.progress, direction);
            if place != () {
                this.progress.previous = this.progress.place;
                this.progress.place = place;
                this.tell(screen, values.told);
                screen.sound(values.sounds.move);
                return;
            }
        }
    }
    if port.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.leave(screen, values, "leaving");
    } else if accepts(port) {
        let position = territory_at(this.run.conquest, this.progress.place);
        if position == () || !this.open.contains(position) {
            screen.sound(values.sounds.refuse);
            return;
        }
        this.run.conquest.target = position;
        screen.sound(values.sounds.accept);
        this.map.map_enter();
        this.leave(screen, values, "attacking");
    }
}

fn leave(screen, values, next) {
    this.next = next;
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
}

fn goes_on(screen) {
    let screens = mode_common(screen).screens;
    let run = this.run;
    if this.next == "leaving" {
        screen.open(screens.choice, #{ mode: run.mode, port: run.players[0].port });
    } else if this.next == "ending" {
        run.run_ends(screen);
    } else {
        screen.open(screens.opening, mode_opening(screen, run));
    }
}
