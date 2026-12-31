// Everything about a borg or a part of a borg, over the screen that visits it.
// The arguments give the `thing`, whether it `is_crystal`, and whether the player `is_owner` of such a borg.

fn start(screen) {
    let values = screen.values;
    let thing = screen.arguments.thing;
    let facts = sheet_facts(screen, thing, screen.arguments.is_crystal);
    screen.background(values.background[0], values.background[1], values.background[2]);
    let back = screen.layer();
    back.haze_with("sheet");
    let middle = screen.layer();
    let front = screen.layer();
    front.sorted = true;
    for layer in [back, middle, front] {
        layer.light_with("lights");
    }
    for layer in [back, front] {
        layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.pieces.field_of_view);
    }
    for layer in [middle, front] {
        layer.has_haze = false;
    }
    this.pages = if facts.is_crystal { [values.crystal_page] } else { values.pages };
    if facts.attacks.is_empty() || !screen.arguments.is_owner {
        this.pages.retain(|page| page != values.owned_page);
    }
    let first = this.pages.index_of(if facts.is_crystal { values.crystal_page } else { values.first_page });
    // The page the player reads first is the first one, and the others follow it.
    this.pages = this.pages.extract(first) + this.pages.extract(0..first);
    this.facts = facts;
    this.layers = #{ back: back, front: front, words: screen.layer() };
    this.figure = if !facts.is_crystal { new_sheet_figure(screen, middle, thing) };
    this.lay_out(screen);
    this.state = "arriving";
    this.tick = 0;
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
}

// Puts the pages where the shape of the picture leaves room for them.
fn lay_out(screen) {
    let values = screen.values;
    let facts = this.facts;
    this.boards = new_sheet_boards(values.boards, screen.spread, this.pages, facts.attacks.len());
    facts.turns_pages = this.boards.views.len() > 1 && !this.boards.is_wide;
    this.pieces = new_sheet_pieces(screen, this.layers.back, this.layers.front, facts, this.boards.hold);
    this.texts = new_sheet_texts(screen, this.layers.words, screen.arguments.thing, facts, this.boards.hold);
    if this.figure != () {
        this.figure.layer.hold = [this.boards.borg_hold, 0.0];
    }
    this.show_view(values);
}

// The window has another shape: the page the player reads stays there.
fn fit(screen) {
    let page = this.boards.first[this.boards.view];
    let pieces = this.pieces;
    for layer in this.layers.values() {
        layer.clear();
    }
    this.lay_out(screen);
    for name in ["turn", "tick", "hint_tick"] {
        this.pieces[name] = pieces[name];
    }
    this.boards.boards_show(page);
    this.show_view(screen.values);
}

// What the pieces and the texts tell.
fn sheet_facts(screen, thing, is_crystal) {
    let borg = screen.definitions("borgs")[thing.borg];
    let facts = #{
        is_crystal: is_crystal,
        number: sheet_number(screen, thing.borg),
        colour: screen.values.colours.index_of(thing.colour),
        rarity: borg.rarity[thing.colour],
        attacks: [],
    };
    if is_crystal {
        return facts;
    }
    for (mark, slot) in borg.sheet.attacks {
        if mark >= 0 {
            facts.attacks.push(#{ slot: slot, mark: mark });
        }
    }
    facts += #{
        energy: borg.energy_cost[thing.colour],
        level: thing.level + 1,
        // A borg that was hurt has what it was left with.
        health: thing.get("health") ?? borg_health(screen, thing),
        experience: thing.experience,
        flight: borg.sheet.flight,
        jump: borg.sheet.jump,
        strengths: borg.sheet.strengths,
    };
    facts
}

// Shows the pages of the view.
fn show_view(values) {
    let settings = values.boards;
    let view = this.boards.views[this.boards.view];
    this.pieces.sheet_show_pages(settings, view, this.boards.views.len() > 1);
    for name in this.texts.keys() {
        for line in this.texts[name] {
            line.text.visible = name in view;
            if line.text.visible {
                line.line_place(settings, name, view[name]);
            }
        }
    }
}

fn update(screen) {
    let values = screen.values;
    switch this.state {
        "arriving" => this.arrive(screen, values),
        "reading" => {
            this.read(screen, values);
            this.turn_figure(screen);
        }
        "leaving" => {
            this.turn_figure(screen);
            if !screen.is_fading {
                screen.close();
                this.state = "over";
            }
        }
        _ => (),
    }
    this.pieces.sheet_pieces_update(values.pieces);
}

// The borg comes closer while the screen appears.
fn arrive(screen, values) {
    this.tick += 1;
    if this.figure != () {
        if this.tick <= values.fade {
            this.figure.figure_place(values.figure, values.figure.far * (1.0 - eased(this.tick, values.fade)));
        }
        this.figure.figure_turn(screen);
        this.figure.figure_look(values.figure);
    }
    if this.tick > values.fade && !screen.is_fading {
        this.state = "reading";
    }
}

// Goes from page to page, or leaves.
fn read(screen, values) {
    this.pieces.tick = (this.pieces.tick + 1) % values.pieces.arrows.ticks;
    let is_next = screen.pressed("right");
    if screen.pressed("cancel") {
        this.state = "leaving";
        screen.sound(values.sounds.cancel);
        screen.fade_out([0.0, 0.0, 0.0], values.fade);
    } else if (is_next || screen.pressed("left")) && this.boards.boards_turn(if is_next { 1 } else { -1 }) {
        this.show_view(values);
        screen.sound(values.sounds.move);
    }
}

fn turn_figure(screen) {
    if this.figure != () {
        this.figure.figure_update(screen);
    }
}
