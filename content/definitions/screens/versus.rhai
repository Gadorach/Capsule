// The players of the versus load their files, join, choose their sides, the rules and their forces, then fight.
// `this` holds the pages, the players and what they have chosen.

fn start(screen) {
    let values = screen.values;
    let tables = screen.definitions("tables");
    this.tick = 0;
    this.repeat = values.repeat;
    this.ports = [];
    for player in 0..4 {
        this.ports.push(screen.port(player));
    }
    this.setup = if "setup" in screen.arguments { screen.arguments.setup } else { new_versus_setup(screen, values) };

    this.quarters = versus_quarters(screen, values.scene, tables.versus_panel);
    this.panels = [];
    let world = screen.layer();
    world.look_with(values.scene, values.field_of_view);
    let front = screen.layer();
    front.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    for layer in [world, front] {
        layer.light_with(values.scene);
        layer.has_haze = false;
        layer.sorted = true;
    }
    this.front = front;
    this.room = new_versus_room(world, values.room);
    this.devices = new_versus_devices(world, values.devices);
    this.card = new_versus_card(world, values.card);
    this.boxes = new_versus_boxes(world, tables.versus_boxes.rows, values.boxes);
    this.words = new_versus_words(front, tables.versus_hints.rows, values.words);
    this.board = new_versus_board(front, tables.versus_board.rows, tables.versus_numbers.rows, values.board);
    this.question = new_menu_question(front, values.scene, tables.menu_question);
    this.versus_begin(screen, values);
    this.versus_opens(screen, values);

    this.fit(screen);
    screen.music(values.music);
    let shade = if this.setup.has_fought { [0.0, 0.0, 0.0] } else { values.first_shade };
    screen.fade_in(shade, values.fade);
}

// The window has another shape.
fn fit(screen) {
    let values = screen.values;
    let colour = if screen.spread[1] > 1.0 { values.high_background } else { values.background };
    screen.background(colour[0], colour[1], colour[2]);
}

fn versus_begin(screen, values) {
    this.step = "arriving";
    this.timer = 0;
    this.pages = menu_pages(["loading", "joining", "sides", "rules"]);
    this.files = this.setup.files.map(|number| brought_file(screen, brought_campaign(screen, number)));
    this.is_loading = false;
    this.rules = this.setup.rules;
    this.rules_open();
    // Whether the controllers go at once to their places.
    this.jumps = true;
    this.arranges = false;
    // Players who leave the game when the page where they join comes back.
    this.back = [];
    this.asks = false;
    this.is_sure = false;
    this.answer = 0;
    this.places = [0, 1, 2, 3];
    this.players = [];
    for player in 0..4 {
        this.players.push(#{
            kind: "away",
            place: player,
            over: player,
            is_seen: false,
            is_connected: false,
            figure: #{ place: [0.0, 0.0, 0.0], turns: [0.0, 0.0] },
        });
    }
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    for (port, player) in this.ports {
        this.players[player].is_connected = port.is_there;
        if port.is_there {
            this.versus_meets(screen, player);
        }
    }
    switch this.page {
        "opening" => if !screen.is_fading {
            this.page_goes((), if this.setup.has_fought { "joining" } else { "loading" });
        },
        "loading" => this.loading_update(screen, values),
        "joining" => this.joining_update(screen, values),
        "sides" => this.sides_update(screen, values),
        "rules" => this.rules_update(screen, values),
        "choice" => this.forces_update(screen, values),
        "starting" => this.starting_update(screen, values),
        "leaving" => this.leaving_update(screen, values, !this.files.is_empty(), #{ screen: values.title, arguments: #{ selected: values.title_choice } }),
        "gone" => if this.leaving_ends(screen) {
            return;
        },
    }
    if this.page in ["opening", "loading", "joining"] {
        this.joining_place(screen, values);
    }
    this.versus_draw(screen, values);
}

fn versus_draw(screen, values) {
    // The boxes stay behind once the camera is at the sides.
    let is_there = this.room.frame < values.sides.frame;
    let files = this.files.len();
    this.room.room_draw(this.players, this.pages.sides.is_accepted);
    this.devices.devices_draw(screen, this.players, this.room.frame, this.room.room_left(), this.jumps);
    this.card.versus_card_draw(this.is_loading);
    if this.boxes.boxes_draw(files, is_there) > 0 {
        screen.sound(values.sounds.box);
    }
    if !this.panels.is_empty() {
        this.panels_draw(screen, values);
    }
    this.words.words_draw(this.pages, files, this.is_loading || this.asks, this.asks);
    let numbers = this.rules.energies + [this.versus_seconds(values)];
    this.board.board_draw(this.pages.rules.is_there, numbers, this.rule);
    this.question.question_draw(this.asks, this.answer, this.is_sure, this.tick);
}

// Whether a player presses a button, even one who has not joined.
fn any_pressed(button) {
    this.ports.some(|port| port.pressed(button))
}

// The players who have joined and press a button.
fn joined_who(button) {
    this.joined_who(button, "pressed")
}

fn joined_who(button, how) {
    let found = [];
    for (port, player) in this.ports {
        if this.players[player].kind == "joined" && asked(port, button, how, this.repeat) {
            found.push(player);
        }
    }
    found
}
