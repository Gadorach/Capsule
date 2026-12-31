// The hits the player has given in a row, on the enemies and on the allies.
// In the functions that change it, `this` is the hits.

fn new_battle_combo(settings, layer) {
    settings.place[0] += settings.shift;
    let rows = #{};
    for kind in settings.rows.keys() {
        let row = settings.rows[kind];
        let digits = [];
        for x in row.digits {
            digits.push(gauge_put(layer, settings.scene, row.digit, [settings.place[0] + x, 0.0, 0.0]));
        }
        let labels = [gauge_put(layer, settings.scene, row.label, settings.place)];
        if "start" in row {
            labels.push(gauge_put(layer, settings.scene, row.start.piece, settings.place));
        }
        rows[kind] = #{ digits: digits, labels: labels, count: 0, shown: 0, wait: 0, shake: 0 };
    }
    #{ settings: settings, rows: rows }
}

// The hits of `partner`, who may be nobody, are its own too.
fn combo_update(hits, unit, partner) {
    for hit in hits {
        if hit.attacker == unit || hit.attacker == partner {
            let kind = if hit.is_ally { "allies" } else { "enemies" };
            this.rows[kind].count = min(this.rows[kind].count + 1, this.settings.most);
            this.rows[kind].wait = this.settings.ticks;
        }
    }
    for kind in this.rows.keys() {
        this.combo_count(kind);
        this.combo_draw(kind, this.settings.rows[kind]);
    }
}

fn combo_count(kind) {
    let row = this.rows[kind];
    row.shake = max(row.shake - 1, 0);
    if row.count != row.shown {
        row.shown = row.count;
        if row.shake == 0 {
            row.shake = this.settings.shake.ticks;
        }
    }
    if row.wait > 0 {
        row.wait -= 1;
    } else {
        row.count = 0;
    }
    this.rows[kind] = row;
}

fn combo_draw(kind, settings) {
    let place = this.settings.place;
    let row = this.rows[kind];
    let count = row.shown.to_string();
    let further = settings.label_step * (count.len() - 1);
    for label in row.labels {
        label.visible = row.shown > 0;
        label.x = place[0] + further;
        label.y = place[1] + settings.label_rise;
    }
    if "start" in settings {
        row.labels[1].x += settings.start.from + settings.start.step * (count.len() - 1);
    }
    for position in 0..row.digits.len() {
        let digit = row.digits[position];
        digit.visible = row.shown > 0 && position < count.len();
        if !digit.visible {
            continue;
        }
        digit.look = parse_int(count.sub_string(count.len() - 1 - position, 1));
        let shake = if row.shake > 0 { settings.shakes[row.shake % settings.shakes.len()] } else { 0.0 };
        digit.y = place[1] + settings.digits_rise + if position % 2 == 0 { shake } else { -shake };
        digit.z = place[2] + this.settings.digits_depth;
    }
}
