// The time left before the end of the battle, when it has one.
// In the functions that change it, `this` is the timer.

fn new_battle_timer(settings, layer) {
    let digits = [];
    for position in 0..settings.digits.places.len() {
        digits.push(gauge_put(layer, settings.scene, settings.digits.last, settings.place));
    }
    let endless = if "endless" in settings {
        gauge_put(layer, settings.scene, settings.endless, settings.place)
    };
    #{
        settings: settings,
        endless: endless,
        dial: gauge_put(layer, settings.scene, settings.dial, settings.place),
        back: gauge_put(layer, settings.scene, settings.back.piece, settings.place),
        digits: digits,
        full: (),
        shown: 0,
        left: (),
        is_filling: true,
        count: 0,
    }
}

fn timer_update(ticks_left) {
    for part in this.digits + [this.dial, this.back] {
        part.visible = ticks_left != ();
    }
    if this.endless != () {
        this.endless.visible = ticks_left == ();
    }
    if ticks_left == () {
        return;
    }
    if this.full == () {
        this.full = ticks_left;
    }
    this.timer_count(ticks_left);
    this.timer_draw();
}

// The time fills at first, then follows the clock.
fn timer_count(ticks_left) {
    if this.left != ticks_left {
        this.left = ticks_left;
        this.count += 1;
    }
    if this.is_filling {
        this.shown = min(this.shown + this.full / this.settings.filling + 1, this.full);
        this.is_filling = this.shown < this.full;
    } else {
        this.shown = ticks_left;
    }
}

fn timer_draw() {
    let settings = this.settings;
    let seconds = this.shown / settings.second;
    let is_late = !this.is_filling && seconds < settings.late;
    let is_lit = is_late && this.count / settings.blink % 2 == 1;
    this.dial.turn_z = 360.0 * (1.0 - this.shown.to_float() / this.full);
    let back = if is_lit { settings.back.lit } else { settings.back.dark };
    this.back.z = settings.place[2] + settings.back.depth;
    this.back.paint(back.colour[0], back.colour[1], back.colour[2]);
    this.back.opacity = back.opacity;
    this.timer_write(min(seconds, settings.most), is_lit);
}

fn timer_write(seconds, is_lit) {
    let settings = this.settings.digits;
    let digits = seconds.to_string();
    let places = settings.places[digits.len() - 1];
    for position in 0..this.digits.len() {
        let digit = this.digits[position];
        digit.visible = position < digits.len();
        if !digit.visible {
            continue;
        }
        let piece = if position == 0 { settings.last } else { settings.others };
        digit.piece = if is_lit { piece + settings.lit } else { piece };
        digit.look = parse_int(digits.sub_string(position, 1));
        digit.place(places[position][0], places[position][1], places[position][2]);
        digit.size = settings.size;
    }
}
