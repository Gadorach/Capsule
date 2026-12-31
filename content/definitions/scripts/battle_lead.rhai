// Leads a battle from its first moment to the results, whoever plays it.
// In the functions that change it, `this` is the lead.

// `about` has the scene of what must be done, if the battle has one, the commanders who speak of the result,
// the settings of the faces of those who speak during the battle, the names of the players by controller,
// what an enemy says before it falls, and whether portraits cross the screen when the team of the player bursts.
fn new_battle_lead(screen, about) {
    let tables = screen.definitions("tables");
    let settings = tables["battle_lead"];
    let bars = new_battle_bars(screen, settings.bars);
    let panel = new_battle_panel(screen);
    let lead = #{
        settings: settings,
        about: about,
        bars: bars,
        panel: panel,
        pause: new_battle_pause(settings.pause + #{ scene: panel.scene }, panel_layer(screen, panel)),
        objective: [],
        // Faces of those who speak, or nothing when nobody has one.
        faces: (),
        // Portraits of those who burst, or nothing in the battles that do not show them.
        portraits: (),
        results: (),
        // What the enemy that has just lost still has to say.
        unsaid: [],
        state: "arriving",
        tick: 0,
        // Whether the players have left the battle before its end.
        is_given_up: false,
    };
    if "faces" in about {
        let layer = panel_layer(screen, panel);
        lead.faces = new_battle_faces(about.faces, layer.held(about.faces.hold));
    }
    if "shows_bursts" in about {
        lead.portraits = new_burst_portraits(screen);
    }
    screen.runs_battle = true;
    screen.plays_battle = false;
    lead
}

// The buttons of a player, or every control when only one plays.
fn battle_pad(screen, port) {
    if port == () { screen } else { screen.port(port) }
}

fn lead_becomes(state) {
    this.state = state;
    this.tick = 0;
}

fn lead_update(screen) {
    let ticks = this.settings.ticks;
    if this.pause.is_open && this.state != "leaving" {
        this.lead_update_pause(screen);
        return;
    }
    if this.state == "playing" && this.lead_stop(screen) {
        return;
    }
    this.tick += 1;
    switch this.state {
        "arriving" => {
            // The players can leave what the cameras show first.
            screen.leaves_path = pressing_seat(screen) != ();
            if !screen.battle.expects_units {
                screen.leaves_path = false;
                this.lead_start();
            }
        }
        "objective" => {
            this.lead_move_objective();
            if this.tick >= ticks.objective {
                this.lead_hide_objective();
                this.lead_get_ready();
            }
        }
        "ready" => {
            if this.tick >= ticks.ready {
                this.panel.banner.banner_show("fight");
                screen.plays_battle = true;
                this.lead_becomes("playing");
            }
        }
        "playing" => {
            if screen.battle.is_over {
                this.lead_finish(screen);
            }
        }
        "leaving" => {
            if !screen.is_fading {
                this.lead_becomes("done");
            }
        }
        _ => this.lead_update_end(screen),
    }
    // Once the players have given up, everything stays as it was until the screen is dark.
    if !this.pause.is_open {
        this.bars.bars_update(!screen.battle.is_over && panel_is_watched(screen));
        let is_marked = this.state in ["playing", "over", "verdict"];
        this.panel.panel_update(screen, is_marked || this.state in ["arriving", "objective", "ready"], is_marked);
        if this.about.contains("faces") {
            this.faces.faces_update(screen);
        }
        if this.about.contains("shows_bursts") {
            this.portraits.portraits_update(screen);
        }
    }
}

fn lead_start() {
    if this.about.contains("objective") {
        for piece in this.settings.objectives.pieces {
            let actor = this.panel.words.actor(this.about.objective, piece);
            actor.play(0);
            this.objective.push(actor);
        }
        this.lead_becomes("objective");
    } else {
        this.lead_get_ready();
    }
}

fn lead_get_ready() {
    this.panel.banner.banner_show("ready");
    this.lead_becomes("ready");
}

// What must be done crosses the screen.
fn lead_move_objective() {
    let rest = this.settings.objectives.rest;
    for actor in this.objective {
        actor.speed = if this.tick >= rest.from && this.tick < rest.to { 0.0 } else { 1.0 };
    }
}

fn lead_hide_objective() {
    for actor in this.objective {
        this.panel.words.remove(actor);
    }
    this.objective = [];
}

// Opens the menu of the pause for the first player who asks for it.
fn lead_stop(screen) {
    let seat = pressing_seat(screen);
    if seat == () {
        return false;
    }
    screen.runs_battle = false;
    screen.hush();
    this.pause.battle_pause_open(screen, seat.port);
    true
}

// The view of the first player who presses the button of the pause, if one does.
fn pressing_seat(screen) {
    for position in 0..screen.battle.seats.len() {
        if !screen.battle.seats[position].is_player {
            continue;
        }
        if battle_pad(screen, screen.battle.seats[position].port).pressed("start") {
            return screen.battle.seats[position];
        }
    }
}

fn lead_update_pause(screen) {
    switch this.pause.battle_pause_update(screen) {
        "back" => {
            this.pause.battle_pause_close();
            screen.unhush();
            screen.runs_battle = true;
        }
        "give_up" => {
            this.is_given_up = true;
            this.lead_leave(screen, this.settings.pause.fade);
        }
    }
}

fn lead_leave(screen, ticks) {
    screen.fade_out([0.0, 0.0, 0.0], ticks);
    screen.silence(ticks);
    screen.end_voices(ticks);
    this.lead_becomes("leaving");
}
