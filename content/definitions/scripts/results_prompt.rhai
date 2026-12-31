// The button that goes on, and the arrows that tell of more lines.
// In the functions that change them, `this` is the button or the arrows.

fn new_results_prompt(settings, layer) {
    let prompt = settings.prompt;
    let actors = [];
    for part in prompt.pieces {
        let place = [prompt.place[0], prompt.place[1] + part.place[1] * prompt.size[1], prompt.place[2] + part.place[2]];
        actors.push(put_stretched(layer, settings, part.piece, place, prompt.size));
    }
    #{ actors: actors, beat: prompt.beat, tick: 0 }
}

fn prompt_update(is_shown) {
    let last = this.actors.len() - 1;
    let turn = this.tick / this.beat % 2;
    for position in 0..this.actors.len() {
        this.actors[position].visible = is_shown && (position < last - 1 || position == last - 1 + turn);
    }
    this.tick += 1;
}

fn new_results_arrows(settings, layer) {
    let arrows = settings.arrows;
    let actors = [];
    for height in arrows.heights {
        let held = layer.held([0.0, if height > 0.0 { 1.0 } else { -1.0 }]);
        let arrow = put_stretched(held, settings, arrows.piece, [0.0, height, arrows.depth], arrows.size);
        arrow.turn_z = 180.0 * actors.len();
        actors.push(arrow);
    }
    #{ actors: actors, beat: arrows.beat, tick: 0 }
}

// `are_there` tells whether there are lines above, then below.
fn arrows_update(is_shown, are_there) {
    let is_lit = this.tick / this.beat % 2 == 1;
    for position in 0..this.actors.len() {
        this.actors[position].visible = is_shown && is_lit && are_there[position];
    }
    this.tick += 1;
}
