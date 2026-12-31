// What the player reads before a battle: the two sides, the arena and the goal.
// In the functions that change it, `this` is the panel.

fn new_campaign_panel(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        // Closed, `opening`, `open`, `aside`, `going` or `coming`.
        state: "closed",
        tick: 0,
        parts: [],
        board: (),
        // Face of the ally, which the player may choose, and its position among the parts.
        ally: (),
        ally_part: 0,
        is_free: false,
    }
}

// Opens the panel of a mission.
fn panel_open(screen, mission, ally, is_aside) {
    let settings = this.settings;
    this.panel_close();
    this.state = if is_aside { "aside" } else { "opening" };
    this.tick = 0;
    this.board = put(this.layer, settings.scene, settings.board.piece, settings.board.place);
    this.board.play(0);
    this.board.speed = 0.0;
    this.panel_put(settings.scene, settings.goals[min(mission.picture, settings.goals.len() - 1)], settings.goal);
    this.panel_put(`arena_${file_number(mission.arena)}`, 0, settings.arena);
    if mission.picture >= settings.goals.len() {
        this.panel_put(`goal_${two_digits(mission.picture - settings.goals.len())}`, 0, settings.picture);
    }
    for part in settings.parts {
        this.panel_put(settings.scene, part.piece, part.place);
    }
    this.panel_put_sides(screen, mission, ally);
}

// How the name of a file ends: with a number for those of the disc, with a name for those of a mod.
fn file_number(number) {
    if type_of(number) == "string" { number } else { two_digits(number) }
}

// A number in the names of the files of the disc.
fn two_digits(number) {
    let digits = number.to_hex();
    if digits.len() < 2 { `0${digits}` } else { digits }
}

fn panel_put(scene, piece, place) {
    this.panel_add(put(this.layer, scene, piece, place), place)
}

fn panel_add(actor, place) {
    actor.visible = false;
    this.parts.push(#{ actor: actor, x: place[0] });
    actor
}

fn panel_put_sides(screen, mission, ally) {
    let settings = this.settings;
    let faces = settings.faces;
    if mission.sides == 0 {
        this.panel_put_face(this.panel_face(screen, 0), faces.ours_alone[0], 0);
    } else {
        // The commander comes first when the player only helps.
        let is_helping = mission.sides == settings.helping_sides;
        let leader = if is_helping { mission.ally } else { 0 };
        let second = if is_helping { 0 } else { ally };
        this.panel_put_face(this.panel_face(screen, leader), faces.ours_together[0], 0);
        this.ally = this.panel_put_face(this.panel_face(screen, second), faces.ours_together[1], 1);
        this.ally_part = this.parts.len() - 1;
        this.is_free = mission.sides == settings.free_sides;
        if this.is_free {
            let place = faces.ours_together[1];
            this.panel_put(settings.scene, settings.unknown, [place[0], place[1], place[2] - 0.5]);
        }
    }
    let others = mission.opponents.filter(|opponent| !is_numbered(opponent) || opponent >= 0);
    let is_alone = others.len() < mission.opponents.len() || others[1] == 0;
    let theirs = if is_alone { faces.theirs_alone } else { faces.theirs_together };
    for position in 0..theirs.len() {
        this.panel_put_face(this.panel_face(screen, others[position]), theirs[position], position + 2);
    }
}

// Where the face of a commander is. One that a mod brings tells it with its `face`, or has the one it is like.
fn panel_face(screen, commander) {
    let settings = this.settings;
    let number = commander;
    if !is_numbered(commander) {
        let known = screen.definitions("commanders")[commander];
        if "face" in known {
            return known.face;
        }
        number = screen.look_alike(commander);
    }
    #{ scene: settings.scene, piece: if number == () { settings.unknown } else { settings.commanders[number] } }
}

// A face, the bubble around it and its shadow.
fn panel_put_face(face, place, side) {
    let settings = this.settings;
    let faces = settings.faces;
    let bubble = this.panel_put(settings.scene, faces.bubble, [place[0], place[1], place[2] - 1.0]);
    let shadow = this.panel_put(settings.scene, faces.bubble, [place[0], place[1] + faces.shadow, place[2] - 2.0]);
    bubble.turn_z = faces.turns[side];
    shadow.turn_z = faces.turns[side];
    shadow.paint(0.0, 0.0, 0.0);
    this.panel_add(put_likeness(this.layer, face, place), place)
}

// Shows the ally the player has chosen, the last face being the one of nobody.
fn panel_show_ally(screen, ally) {
    if !this.is_free {
        return;
    }
    let face = this.panel_face(screen, if ally == 0 { this.settings.commanders.len() - 1 } else { ally });
    let place = this.settings.faces.ours_together[1];
    this.layer.remove(this.ally);
    this.ally = put_likeness(this.layer, face, place);
    this.ally.visible = false;
    this.parts[this.ally_part].actor = this.ally;
}

fn panel_go(state) {
    this.state = state;
    this.tick = 0;
}

fn panel_close() {
    if this.board != () {
        this.layer.remove(this.board);
        this.board = ();
    }
    for part in this.parts {
        this.layer.remove(part.actor);
    }
    this.parts = [];
    this.ally = ();
    this.is_free = false;
    this.state = "closed";
}

fn panel_update() {
    if this.state == "closed" {
        return;
    }
    let settings = this.settings;
    this.tick += 1;
    let aside = 0.0;
    switch this.state {
        "opening" => {
            this.board.frame = min(this.tick, settings.opening);
            if this.tick >= settings.opening {
                this.panel_go("open");
            }
        }
        "going" => {
            aside = eased(this.tick, settings.ticks);
            if this.tick > settings.ticks {
                this.panel_go("aside");
            }
        }
        "aside" => aside = 1.0,
        "coming" => {
            aside = 1.0 - eased(this.tick, settings.ticks);
            if this.tick > settings.ticks {
                this.panel_go("open");
            }
        }
    }
    if this.state != "opening" {
        this.board.frame = settings.opening;
    }
    this.board.x = settings.board.place[0] + settings.aside * aside;
    let is_shown = this.state != "opening" || this.tick >= settings.shown;
    for part in this.parts {
        part.actor.visible = is_shown;
        part.actor.x = part.x + settings.aside * aside;
    }
    if this.is_free {
        this.ally.opacity = aside;
    }
}
