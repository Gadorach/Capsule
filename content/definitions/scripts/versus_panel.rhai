// The quarter of a player of the versus, or of the machine: its background, what its buttons do and its force.
// In the functions that change it, `this` is the panel. What a player does is `there`, then `active`, then `accepted`.

fn new_versus_panel(quarter, settings, tables) {
    let layer = quarter.layer;
    let scene = quarter.scene;
    let kind = quarter.kind;
    let does = settings.does[kind];
    let panel = #{
        quarter: quarter,
        kind: kind,
        settings: settings,
        back: put_plain(layer.fitted("stretched"), scene, settings.back.piece, [0.0, 0.0, settings.back.depth]),
        light: settings.back.kinds[kind],
        tick: 0,
        arrow_tick: 0,
        // The file, the force and the energy that are shown.
        shown: (),
        rows: [],
        // What only some quarters have.
        file: (),
        veil: (),
        name: (),
        stage: (),
        votes: (),
    };
    if kind == "closed" {
        return panel;
    }
    panel.words = [];
    if kind == "joined" {
        let above = layer.held(settings.words.hold);
        for word in settings.words.words {
            if word.doing in does {
                panel.words.push(new_menu_word(above, scene, word.piece, word.place, 0) + #{ doing: word.doing });
            }
        }
    }
    let hints = settings.hints;
    panel.hints = [];
    for row in panel_hint_rows(hints, kind) {
        let hint = tables.versus_choice_hints.rows[row];
        let shifts = hints.shifts[kind];
        let number = row.to_string();
        let shift = if number in shifts { shifts[number] } else { 0.0 };
        hint.place = [hint.x + shift, hints.height, hints.depth];
        panel.hints.push(new_menu_hint(layer, scene, hint, hints));
    }
    panel.arrows = put_plain(layer.opened(settings.arrows.seam), scene, settings.arrows.piece, settings.arrows.place);
    panel.view = new_force_view(layer, scene, quarter.texts, tables.force_look, settings.force);
    panel.add_marks(settings);
    if "file" in does {
        panel.file = new_file_panel(quarter, settings.file);
    }
    if "computers" in does {
        panel.veil = put_plain(layer.fitted("stretched"), scene, settings.veil.piece, [0.0, 0.0, settings.veil.depth]);
        panel.darkness = 0.0;
    }
    if "name" in does {
        panel.name = new_name_panel(quarter, settings);
    }
    if "stage" in does {
        panel.stage = new_stage_panel(quarter, settings.stage);
        panel.votes = new_votes_panel(quarter, settings.votes, tables.versus_votes.rows);
    }
    panel
}

// What the buttons of a quarter do, by the rows of their hints.
fn panel_hint_rows(hints, kind) {
    hints.rows[kind]
}

// Adds the file of the player and the energy of the side, which come from above.
fn add_marks(settings) {
    let quarter = this.quarter;
    let shift = if this.kind == "joined" { 0.0 } else { settings.machine_shift };
    let above = [shift, settings.mark.above, 0.0];
    let mark = settings.mark;
    this.mark = new_parts(quarter.layer.held(mark.hold), quarter.scene, sum_places(mark.place, above));
    this.mark.stay = sum_places(mark.place, [shift, 0.0, 0.0]);
    this.mark.start = this.mark.place;
    this.mark.box = this.mark.parts_put(mark.piece, [0.0, 0.0, 0.0]);
    this.mark.box.play(0);
    this.mark.box.speed = 0.0;
    this.mark.moment = 0.0;
    let limit = settings.limit;
    this.limit = new_parts(quarter.layer.held(limit.hold), quarter.scene, sum_places(limit.place, above));
    this.limit.stay = sum_places(limit.place, [shift, 0.0, 0.0]);
    this.limit.start = this.limit.place;
    let plate = this.limit.parts_put(limit.plate, [0.0, 0.0, 0.0]);
    plate.look = quarter.side;
    this.limit.parts_put(limit.word.piece, limit.word.place);
}

// Shows a force, or one that is drawn at random when there is none, and the energy of the side.
fn panel_shows(borgs, force, paid, energy) {
    this.view.view_shows(borgs, force, paid, this.quarter.random);
    this.force = force;
    this.borgs = borgs;
    let limit = this.settings.limit;
    this.limit.parts_cut(2);
    let digit = limit.digit;
    digit.piece += this.quarter.side;
    this.limit.parts_write(figures(energy, limit.most), digit, 0.0);
}

// Moves everything by one tick. `votes` is how many times the stage of the player was asked for.
fn panel_draw(screen, choice, votes, most_letters) {
    let settings = this.settings;
    this.tick += 1;
    this.back_draw(settings.back, choice.there);
    if this.kind == "closed" {
        return;
    }
    let is_second = this.tick / settings.hints.ticks % 2 == 1;
    for index in 0..this.hints.len() {
        this.hints[index].hint_draw(choice.active, settings.hints, is_second);
    }
    this.arrows_draw(settings.arrows, choice);
    let is_there = choice.there.force || this.kind == "computer" && choice.accepted.force;
    this.force_draw(settings, is_there, choice.file);
    if this.file != () {
        this.file.file_draw(choice);
    }
    this.members_draw(screen, choice);
    for index in 0..this.words.len() {
        this.words[index].word_draw(choice.there[this.words[index].doing], settings.words.beat, settings.fading);
    }
    if this.veil != () {
        this.darkness = step_to(this.darkness, if choice.there.computers { 1.0 } else { 0.0 }, settings.veil.step);
        this.veil.visible = this.darkness > 0.0;
        this.veil.look = this.darkness;
    }
    if this.name != () {
        this.name.name_draw(choice, this.tick, most_letters);
    }
    if this.stage != () {
        this.stage.stage_draw(choice);
        this.votes.votes_draw(choice, votes);
    }
}

// The colours do not change between two things to do.
fn back_draw(settings, there) {
    let look = if there.between { this.light } else { settings.kinds[this.kind] };
    if this.kind != "closed" {
        for colour in settings.colours {
            if there[colour.doing] {
                look = colour.look;
            }
        }
    }
    this.light = step_to(this.light, look, settings.steps[this.kind]);
    this.back.look = this.light;
}

fn arrows_draw(settings, choice) {
    let is_active = false;
    let is_accepted = false;
    for doing in settings.doings {
        is_active = is_active || choice.active[doing];
        is_accepted = is_accepted || choice.there[doing] && choice.accepted[doing];
    }
    let ticks = if is_active { settings.ticks.active } else { settings.ticks.accepted };
    this.arrows.visible = (is_active || is_accepted) && this.arrow_tick / ticks % 2 == 0;
    this.arrow_tick = if is_active || is_accepted { this.arrow_tick + 1 } else { 0 };
}

fn force_draw(settings, is_there, file) {
    let share = settings.share;
    this.view.view_draw(is_there);
    let lights = settings.mark.lights;
    this.mark.moment += lights.step;
    if this.mark.moment >= lights.count {
        this.mark.moment -= lights.count;
    }
    this.mark.box.look = file;
    this.mark.box.frame = this.mark.moment.to_int();
    this.mark.parts_slide(if is_there { this.mark.stay } else { this.mark.place_outside(this.mark.start, this.mark.stay) }, share);
    this.limit.parts_slide(if is_there { this.limit.stay } else { this.limit.place_outside(this.limit.start, this.limit.stay) }, share);
}
