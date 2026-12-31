// The energy left to each team, above the battle.
// In the functions that change it, `this` is the gauges.

fn new_battle_gauges(settings, layer) {
    let gauges = #{ settings: settings, layer: layer, tick: 0, sides: [], join: () };
    if "join" in settings {
        gauges.join = gauge_put(layer, settings.scene, settings.join.piece, settings.join.place);
    }
    for side in settings.sides {
        let digits = [];
        for position in 0..settings.digits {
            digits.push(gauge_put(layer, settings.scene, side.digit, side.label_place));
        }
        let bars = [];
        let losses = [];
        for turn in settings.turns {
            let bar = gauge_put(layer, settings.scene, side.bar, side.place);
            bar.turn_x = turn;
            bars.push(bar);
            let loss = gauge_put(layer, settings.scene, side.bar, side.place);
            loss.turn_x = turn;
            loss.paint(settings.loss.colour[0], settings.loss.colour[1], settings.loss.colour[2]);
            loss.shade(settings.loss.shade[0], settings.loss.shade[1], settings.loss.shade[2]);
            losses.push(loss);
        }
        let label = gauge_put(layer, settings.scene, side.label, side.label_place);
        gauges.sides.push(#{ bars: bars, losses: losses, label: label, digits: digits, shown: (), aim: (), pace: 1 });
    }
    gauges
}

// Adds a piece of a scene at a place.
fn gauge_put(layer, scene, piece, place) {
    let actor = layer.actor(scene, piece);
    actor.place(place[0], place[1], place[2]);
    actor
}

fn gauges_update(teams) {
    let settings = this.settings;
    this.tick = min(this.tick + 1, settings.arriving);
    let far = settings.far * (1.0 - this.tick.to_float() / settings.arriving);
    if this.join != () {
        this.join.x = settings.join.place[0] + far;
    }
    for team in 0..this.sides.len() {
        this.gauges_count(team, teams[team].energy.to_int());
        this.gauges_draw(team, teams[team], far);
    }
}

// The number goes to the energy that is left, faster when it is far from it.
fn gauges_count(team, energy) {
    let settings = this.settings;
    if this.sides[team].shown == () {
        this.sides[team].shown = energy - 1;
    }
    let shown = this.sides[team].shown;
    let gap = abs(energy - shown);
    if this.sides[team].aim != energy {
        this.sides[team].aim = energy;
        this.sides[team].pace = if gap > settings.slow_gap { gap / settings.slow_gap + 1 } else { 1 };
    }
    let step = min(gap, this.sides[team].pace);
    this.sides[team].shown = if energy > shown { shown + step } else { shown - step };
}

fn gauges_draw(team, energy, far) {
    let settings = this.settings;
    let place = settings.sides[team];
    let side = this.sides[team];
    let is_shown = energy.has_energy && energy.full_energy > 0.0;
    let left = if is_shown { energy.energy / energy.full_energy } else { 0.0 };
    let shown = if is_shown { side.shown / energy.full_energy } else { 0.0 };
    for bar in side.bars {
        bar.visible = left > settings.shortest;
        bar.x = place.place[0] + far;
        bar.width = left;
    }
    for loss in side.losses {
        loss.visible = is_shown && shown > left;
        loss.x = place.place[0] + place.way * settings.length * left + far;
        loss.width = shown - left;
    }
    side.label.visible = is_shown;
    side.label.x = place.place[0] + place.way * settings.length * shown + far;
    let digits = max(side.shown, 0).to_string();
    side.label.shape = digits.len();
    for position in 0..side.digits.len() {
        let digit = side.digits[position];
        digit.visible = is_shown && position < digits.len();
        if digit.visible {
            digit.look = parse_int(digits.sub_string(digits.len() - 1 - position, 1));
            digit.x = side.label.x + place.digits_from + place.digits_step * digits.len() - settings.spacing * position;
            digit.z = place.label_place[2] + settings.digits_rise;
        }
    }
}
