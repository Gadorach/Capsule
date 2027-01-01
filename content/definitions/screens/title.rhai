// The camera goes to the desk, then the player chooses among the gears.

fn start(screen) {
    let values = screen.values;
    // Whatever was played, the campaign of the player is the usual one again.
    screen.use_own_parts();
    keep_prizes(screen);
    // A gear by its position, or a choice of the contents by its name.
    let selected = screen.arguments.get("selected") ?? 0;
    let is_added = type_of(selected) == "string";
    this.selected = if is_added { 0 } else { selected };
    // The menu that is opened again for another content has already arrived.
    this.is_active = "has_arrived" in screen.arguments;
    this.phase = if this.is_active { "menu" } else { "arriving" };
    this.patience = values.patience;
    this.camera = if this.is_active { values.camera.menu } else { values.camera.away };
    this.camera_speed = 0.0;
    // Ticks the camera has come nearer for, and how far it is on the side.
    this.nearing = 0;
    this.aside = 0.0;
    this.next = ();
    // The choices of the contents, none of them being chosen while a gear is, and where the chosen one leads.
    this.added = new_contents_menu(values.added);
    this.added.chosen = if is_added { selected } else { () };
    this.back_to_choice = ();
    this.goal = ();
    // The player who chooses, or the first one when nobody does.
    this.port = 0;
    // The names of those who made the game, then a music that waits until another one has gone away.
    this.credits = ();
    this.music = ();

    this.room = this.build_room(screen, values);
    for range in values.room {
        for piece in range[0]..=range[1] {
            this.room.actor("title", piece);
        }
    }
    this.logo_gears = [];
    for piece in values.logo.pieces {
        let actor = put_logo(this.room, values.logo, piece);
        for gear in values.logo_gears.filter(|gear| gear.piece == piece) {
            // They go on from where the opening left them.
            actor.spin_y = gear.turn * (screen.arguments.get("logo_ticks") ?? 0);
            this.logo_gears.push(#{ actor: actor, turn: gear.turn });
        }
    }
    // Their layer is there in any case, since what is added to the screen names its layer by the rank of it.
    this.rights = add_rights(screen, this.room, values.rights);
    if !("follows_opening" in screen.arguments || this.is_active) {
        for actor in this.rights {
            actor.opacity = 0.0;
            actor.visible = false;
        }
    }
    this.cursor = screen.layer().actor("title", values.cursor);
    this.cursor.play(0);
    this.cursor.frame = values.cursor_frame;
    this.cursor.speed = 0;
    this.cursor_size = this.cursor.size;

    // The flat label of the selected choice is drawn over the cursor.
    this.front = this.build_room(screen, values);
    this.gears = [];
    for choice in values.choices {
        let label = this.front.actor("title", choice.label);
        label.faces_camera = true;
        this.gears.push(#{
            gear: this.room.actor("title", choice.gear),
            ring: this.room.actor("title", choice.ring),
            label: label,
        });
    }

    keep_usual_settings(screen, values.panel);
    this.board = new_option_board(screen);
    follow_options(screen, values.panel);

    if !("silent" in screen.arguments) {
        screen.music(values.music);
    }
    this.show(screen, values);
}

fn build_room(screen, values) {
    let layer = screen.layer();
    layer.look_with("title", values.field_of_view);
    layer.light_with("title");
    layer
}

fn update(screen) {
    let values = screen.values;
    switch this.phase {
        "arriving" => this.arrive(values),
        "menu" => this.choose(screen, values),
        "to_options" => this.approach_options(values),
        "options" => this.change_options(screen, values),
        "credits" => this.follow_credits(screen, values),
        "from_options" => this.leave_options(values),
        "reloading" => if !screen.is_fading {
            screen.reload(this.board.mods.content_choices(), "title", #{ selected: this.selected });
            this.phase = "loading";
        },
        "returning" => this.come_back(screen, values),
        "loading" => (),
        "leaving" => if !screen.is_fading {
            this.go_on(screen);
        },
    }
    if this.music != () && this.phase != "leaving" {
        this.music.wait -= 1;
        if this.music.wait <= 0 {
            screen.music(this.music.number);
            this.music = ();
        }
    }
    screen.stay = if this.phase == "menu" {
        #{ selected: this.added.chosen ?? this.selected, has_arrived: true }
    };
    this.turn(values);
    this.fade_rights(values.rights);
    this.show(screen, values);
    this.show_options(screen, values);
}

// The camera starts slowly.
fn arrive(values) {
    this.camera_speed = min(this.camera_speed + 1.0 / 30.0, 1.0);
    this.camera = min(this.camera + this.camera_speed, values.camera.menu);
    if this.camera >= values.camera.menu {
        this.phase = "menu";
        this.is_active = true;
    }
}

fn choose(screen, values) {
    this.patience -= 1;
    if this.patience <= 0 {
        this.leave(screen, values, values.demonstration, [0, 0, 0]);
        return;
    }
    let added = contents_choices(screen);
    if contents_choice(added, this.added.chosen) == () {
        this.added.chosen = ();
    }
    let direction = asked_direction(screen);
    if direction != () && this.move_on(screen, values, added, direction) {
        this.patience = values.patience;
        screen.sound(values.sounds.move);
    }
    if !accepts(screen) {
        return;
    }
    this.port = accepting_port(screen);
    let chosen = contents_choice(added, this.added.chosen);
    if chosen != () {
        screen.sound(values.sounds.confirm);
        this.goal = chosen.goal;
        this.leave(screen, values, (), values.leaving_colour);
        return;
    }
    if this.selected == values.options_choice {
        screen.sound(values.sounds.accept);
        this.phase = "to_options";
        this.is_active = false;
        this.camera = values.camera.near_options;
        return;
    }
    let choice = values.choices[this.selected];
    let next = values.instead.get(choice.screen) ?? choice.screen;
    if "chooser" in choice && screen.definitions("additions")[choice.chooser].is_on {
        next = choice.chooser;
    }
    if screen.definitions("screens").contains(next) {
        screen.sound(values.sounds.confirm);
        this.leave(screen, values, next, values.leaving_colour);
    } else {
        screen.sound(values.sounds.refuse);
    }
}

// Goes to another choice in a direction, those of the contents being where they are seen, and tells whether it does.
fn move_on(screen, values, added, direction) {
    let way = contents_way(["up", "down", "left", "right"][direction]);
    let chosen = contents_choice(added, this.added.chosen);
    let from = if chosen == () { this.gear_place(this.selected) } else { screen.seen_place(chosen.piece) };
    let nearest = contents_nearest(screen, added, from, way);
    if chosen == () {
        // Reversing the step from an added choice returns to it, even
        // when the gear's original neighbour is closer on screen.
        let back = this.back_to_choice;
        if back != () && back.direction == direction && contents_choice(added, back.name) != () {
            this.added.chosen = back.name;
            this.added.time = 0;
            this.back_to_choice = ();
            return true;
        }
        let next = values.choices[this.selected].next[direction];
        let distance = if next == this.selected { () } else { contents_distance(from, this.gear_place(next), way) };
        if nearest == () || (distance != () && distance <= nearest.distance) {
            let is_other = next != this.selected;
            if is_other { this.back_to_choice = (); }
            this.selected = next;
            return is_other;
        }
    } else {
        let gear = ();
        for place in 0..this.gears.len() {
            let distance = contents_distance(from, this.gear_place(place), way);
            if distance != () && (gear == () || distance < gear.distance) {
                gear = #{ place: place, distance: distance };
            }
        }
        if gear != () && (nearest == () || gear.distance <= nearest.distance) {
            this.back_to_choice = #{ name: this.added.chosen, direction: [1, 0, 3, 2][direction] };
            this.selected = gear.place;
            this.added.chosen = ();
            return true;
        }
    }
    if nearest == () {
        return false;
    }
    this.back_to_choice = ();
    this.added.chosen = nearest.choice.name;
    this.added.time = 0;
    true
}

fn gear_place(place) {
    this.room.project(this.gears[place].gear)
}

fn leave(screen, values, next, colour) {
    this.phase = "leaving";
    this.is_active = false;
    this.next = next;
    screen.fade_out(colour, values.fade);
    screen.silence(values.fade);
}

fn go_on(screen) {
    if this.goal != () {
        this.added.contents_go(screen, this.goal);
        this.goal = ();
        this.phase = "returning";
        return;
    }
    screen.open(this.next, #{ selected: this.selected, skips_logos: true, port: this.port });
}

// The screen that a choice of the contents has shown over this one is closed.
fn come_back(screen, values) {
    screen.fade_in(values.leaving_colour, values.fade);
    screen.music(values.music);
    this.phase = "menu";
    this.is_active = true;
    this.patience = values.patience;
}

fn turn(values) {
    for choice in this.gears {
        choice.gear.spin_y += values.gear_turn;
        if choice.ring.visible {
            choice.ring.turn_y -= values.gear_turn;
        }
    }
    this.cursor.spin_z += values.cursor_turn;
    for gear in this.logo_gears {
        gear.actor.spin_y += gear.turn;
    }
}

fn fade_rights(rights) {
    for actor in this.rights {
        actor.opacity = max(0.0, actor.opacity - rights.fading);
        actor.visible = actor.opacity > 0;
    }
}

// What the cursor goes around: the gear of the player, or their choice of the contents when it has a label as the gears do.
// Nothing for the other choices of the contents.
fn pointed(screen, added) {
    let chosen = contents_choice(added, this.added.chosen);
    if chosen == () {
        this.gears[this.selected].gear
    } else if "label" in chosen {
        screen.piece(chosen.piece)
    }
}

fn show(screen, values) {
    let shows_options = this.phase in ["to_options", "options", "credits", "from_options", "reloading", "loading"];
    let added = contents_choices(screen);
    let pointed = this.pointed(screen, added);
    this.show_room(screen, values, !shows_options, pointed ?? this.gears[this.selected].gear);
    for (choice, place) in this.gears {
        let is_there = !shows_options || place == values.options_choice;
        let is_selected = this.is_active && this.added.chosen == () && place == this.selected;
        choice.gear.visible = is_there;
        choice.ring.visible = is_there && !is_selected;
        choice.label.visible = is_selected;
    }
    if pointed != () {
        let place = this.room.project(pointed);
        this.cursor.place(place.x, place.y, place.z);
    }
    this.cursor.visible = this.is_active && pointed != ();
    this.show_added(screen, added, !shows_options);
}

// The choices of the contents that have a label are things of the room, whose words come and go with those of the gears.
// The others are only there while the player chooses.
fn show_added(screen, added, has_words) {
    let is_there = this.phase in ["menu", "leaving"];
    for choice in added {
        if !("label" in choice) {
            let actor = screen.piece(choice.piece);
            actor.visible = is_there;
        } else if screen.has_piece(choice.label) {
            let label = screen.piece(choice.label);
            label.leans_to_camera = true;
        }
    }
    this.added.contents_show(screen, added);
    contents_dress(screen, added, if this.is_active { this.added.chosen } else { () }, has_words);
    contents_near(screen, added, this.room.camera_eye);
}

// The camera comes nearer to the desk in a high picture, where it goes to the side of what is chosen.
fn show_room(screen, values, is_near, chosen) {
    let closer = values.closer;
    this.nearing = if is_near { min(this.nearing + 1, closer.ticks) } else { max(this.nearing - 1, 0) };
    let zoom = 1.0 + closer.share * (screen.spread[1] - 1.0) * eased(this.nearing, closer.ticks);
    let view = values.field_of_view;
    if zoom > 1.0 {
        view = 2.0 * atan(tan((view / 2.0).to_radians()) / zoom).to_degrees();
    }
    for layer in [this.room, this.front] {
        layer.look_with("title", view);
        layer.camera_frame = this.camera;
    }
    let to = 0.0;
    if zoom > 1.0 {
        let far = this.room.project(chosen).x - closer.middle;
        this.room.camera_shift = [1.0, 0.0, 0.0];
        let step = this.room.project(chosen).x - closer.middle - far;
        to = (max(min(far, closer.side), -closer.side) - far) / step;
    }
    this.aside += (to - this.aside) * closer.speed;
    this.room.camera_shift = [this.aside, 0.0, 0.0];
    this.front.camera_shift = [this.aside, 0.0, 0.0];
    this.cursor.size = this.cursor_size * zoom;
}

// The first start has no settings yet.
fn keep_usual_settings(screen, panel) {
    if screen.saved("options") == () {
        screen.keep("options", usual_settings(panel));
    }
}

fn approach_options(values) {
    this.camera += 1;
    if this.camera >= values.camera.options {
        this.phase = "options";
    }
}

fn leave_options(values) {
    this.camera -= 1;
    if this.camera <= values.camera.near_options {
        this.camera = values.camera.menu;
        this.phase = "menu";
        this.is_active = true;
        this.patience = values.patience;
    }
}

// Goes back to the options at the end of the names, or as soon as a player asks for it.
fn follow_credits(screen, values) {
    if !this.credits.roll_update() || screen.pressed("cancel") {
        this.credits.roll_end();
        this.credits = ();
        this.phase = "options";
        this.change_music(screen, values.music, values.panel.music_fade);
    }
}

fn change_music(screen, music, fade) {
    screen.silence(fade);
    this.music = #{ number: music, wait: fade };
}

