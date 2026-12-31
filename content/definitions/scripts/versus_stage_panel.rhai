// The stages a player of the versus can ask for, one at a time, and how many times the stage was asked for.
// In the functions that change them, `this` is one of the two panels.

fn new_stage_panel(quarter, settings) {
    let layer = quarter.layer;
    let scene = quarter.scene;
    let panel = #{
        settings: settings,
        stages: quarter.stages,
        still: new_parts(layer, scene, settings.start),
        moving: new_parts(layer, scene, settings.start),
        pictures: [],
        // The place in the list of the stage that is shown, and how far it is from the middle.
        stage: (),
        shift: 0.0,
        // How many stages there are on each side of the middle one.
        around: (),
    };
    panel.stage_fit();
    for part in settings.others {
        let actor = panel.still.parts_put(part.piece, part.place);
        actor.turn_x = part.turn;
    }
    panel.name = panel.still.parts_put(settings.name.piece, settings.name.place);
    panel.name.turn_x = settings.name.turn;
    panel
}

// Puts as many stages on both sides of the middle one as the picture can show.
fn stage_fit() {
    let settings = this.settings;
    let around = (settings.half_view * this.moving.layer.spread[0] / settings.apart).ceiling().to_int();
    if this.around == around {
        return;
    }
    this.around = around;
    this.moving.parts_cut(0);
    this.pictures = [];
    let frames = settings.frames;
    for index in -around..=around {
        let offset = [settings.apart * index, 0.0, frames.depth];
        for piece in [frames.piece, settings.pictures] {
            let actor = this.moving.parts_put(piece, offset);
            actor.turn_x = frames.turn;
            if piece != frames.piece {
                this.pictures.push(actor);
            }
        }
    }
    if this.stage != () {
        this.stage_shows(this.stage);
    }
}

// Shows a stage between the one before and the one after.
fn stage_shows(stage) {
    this.stage = stage;
    let count = this.stages.len();
    for (picture, index) in this.pictures {
        let shown = (stage + index - this.pictures.len() / 2) % count;
        picture.piece = this.settings.pictures + this.stages[if shown < 0 { shown + count } else { shown }];
    }
    this.name.look = this.stages[stage];
}

fn stage_draw(choice) {
    this.stage_fit();
    let settings = this.settings;
    let stage = choice.stage;
    if this.stage == () {
        this.stage_shows(stage);
    }
    let target = 0.0;
    if this.stage != stage {
        let apart = settings.apart;
        if this.shift.abs() >= apart / 2.0 {
            this.shift += if this.shift > 0.0 { -apart } else { apart };
            this.stage_shows(stage);
        } else {
            // The first stage follows the last one.
            let is_before = stage < this.stage;
            let is_next = (stage - this.stage).abs() <= 1;
            target = if is_before == is_next { apart } else { -apart };
        }
    }
    this.shift = step_to(this.shift, target, settings.step);
    let place = if choice.there.stage {
        settings.stay
    } else if choice.accepted.stage {
        this.still.place_outside(settings.accepted, settings.stay)
    } else {
        this.still.place_outside(settings.start, settings.stay)
    };
    this.still.parts_slide(place, settings.share);
    this.moving.parts_move(sum_places(this.still.place, [this.shift, 0.0, 0.0]));
}

// The plate of the votes, whose word and digits are `parts`.
fn new_votes_panel(quarter, settings, parts) {
    let panel = new_parts(quarter.layer.held(settings.hold), quarter.scene, settings.start);
    panel.settings = settings;
    panel.plate = panel.parts_put(parts[0].piece, parts[0].place);
    panel.digit = #{ piece: parts[2].piece, step: settings.digit.step, place: sum_places(parts[2].place, settings.digit.shift) };
    panel.word = parts[1];
    panel.votes = ();
    // How much the plate is lit.
    panel.light = 0.0;
    panel
}

fn votes_show(votes) {
    this.votes = votes;
    this.parts_cut(1);
    let settings = this.settings;
    let looks = figures(votes, votes);
    let word = this.word;
    let aside = settings.word.away + settings.digit.step * (looks.len() - 1) / 2.0;
    this.parts_put(word.piece, [aside * settings.word.side, word.place[1], word.place[2]]);
    for digit in this.parts_write(looks, this.digit, 0.0) {
        digit.width = settings.digit.size;
        digit.height = settings.digit.size;
    }
}

fn votes_draw(choice, votes) {
    if this.votes != votes {
        this.votes_show(votes);
    }
    this.light = if choice.has_voted { 1.0 } else { max(this.light - this.settings.dimming, 0.0) };
    this.plate.look = this.light;
    this.parts_visit(choice.there.stage, this.settings, this.settings.share, this.settings.fading);
}
