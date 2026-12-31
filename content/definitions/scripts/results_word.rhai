// The word of the victory or of the defeat.
// In the functions that change it, `this` is the word.

fn new_results_word(settings, layer, is_won) {
    let word = settings.word;
    let place = [0.0, word.height, word.depth];
    #{
        settings: settings,
        actor: put_stretched(layer, settings, if is_won { word.won } else { word.lost }, place, [0.0, 0.0]),
        is_won: is_won,
        tick: 0,
        angle: 0.0,
        size: [0.0, 0.0],
        wait: word.joy.wait,
        // What turns or shines around the word.
        others: [],
        is_leaving: false,
    }
}

fn word_update(screen, layer) {
    let word = this.settings.word;
    if this.tick <= word.settled {
        let size = size_at(word.sizes, this.tick);
        this.word_resize([size, size]);
        this.tick += 1;
        if this.tick > word.settled && !this.is_won {
            this.word_surround(layer);
        }
        return;
    }
    this.angle += word.beat;
    let swing = sin(this.angle.to_radians());
    if this.is_won {
        this.word_resize([1.0 + word.joy.swelling * swing, 1.0 - word.joy.swelling * swing]);
        this.word_shine(screen, layer);
    } else {
        this.actor.turn_y = word.sorrow.swaying[0] * swing;
        this.actor.turn_z = word.sorrow.swaying[1] * swing;
        this.word_turn_others();
    }
    if this.is_leaving {
        this.actor.x += word.leaving;
        if this.actor.x < word.far * screen.spread[0] {
            this.actor.visible = false;
            for other in this.others {
                other.actor.visible = false;
            }
        }
    }
}

fn word_resize(size) {
    let own = this.settings.word.size;
    this.size = [size[0] * own[0] * this.settings.stretch, size[1] * own[1]];
    this.actor.width = this.size[0];
    this.actor.height = this.size[1];
}

// Lights appear over the victory and fade by getting smaller.
fn word_shine(screen, layer) {
    let joy = this.settings.word.joy;
    let own = this.settings.word.size;
    this.wait -= 1;
    if this.wait <= 0 && this.others.len() < joy.count {
        this.wait = joy.wait;
        let reach = [];
        for side in 0..2 {
            reach.push(joy.reach[side] * own[side] * sin((screen.random(256) * 360.0 / 256.0).to_radians()));
        }
        let place = [reach[0], this.actor.y + reach[1], this.actor.z + joy.reach[2]];
        let light = put_stretched(layer, this.settings, joy.piece, place, [0.0, 0.0]);
        this.others.push(#{ actor: light, place: reach[0] * this.settings.stretch, size: [joy.size * own[0], joy.size * own[1]] });
    }
    let kept = [];
    for position in 0..this.others.len() {
        let light = this.others[position];
        light.actor.x = this.actor.x + light.place;
        light.actor.width = light.size[0] * this.settings.stretch;
        light.actor.height = light.size[1];
        light.size = [light.size[0] - joy.shrinking, light.size[1] - joy.shrinking];
        if light.size[0] > 0.0 {
            kept.push(light);
        } else {
            layer.remove(light.actor);
        }
    }
    this.others = kept;
}

// What turns around the defeat.
fn word_surround(layer) {
    let sorrow = this.settings.word.sorrow;
    for position in 0..sorrow.count {
        let angles = [];
        for turn in 0..3 {
            angles.push(sorrow.first[turn] + sorrow.apart[turn] * position);
        }
        this.others.push(#{ actor: layer.actor(this.settings.scene, sorrow.piece), angles: angles });
    }
    this.word_turn_others();
}

fn word_turn_others() {
    let sorrow = this.settings.word.sorrow;
    let word = this.actor;
    let sway = word.turn_y.to_radians();
    let lean = word.turn_z.to_radians();
    for position in 0..this.others.len() {
        for turn in 0..3 {
            this.others[position].angles[turn] += sorrow.turns[turn];
        }
        let angles = this.others[position].angles;
        // The place on the word, which is then as wide, as high and as inclined as the word.
        let x = sorrow.reach[0] * sin(angles[0].to_radians()) * this.size[0];
        let y = sorrow.reach[1] * sin(angles[1].to_radians()) * this.size[1];
        let z = sorrow.reach[2] * cos(angles[0].to_radians());
        let ahead = x * cos(sway) + z * sin(sway);
        let actor = this.others[position].actor;
        actor.place(word.x + ahead * cos(lean) - y * sin(lean), word.y + ahead * sin(lean) + y * cos(lean), word.z + z * cos(sway) - x * sin(sway));
        actor.turn_z = word.turn_z + angles[2];
        actor.width = this.size[0];
        actor.height = this.size[1];
    }
}
