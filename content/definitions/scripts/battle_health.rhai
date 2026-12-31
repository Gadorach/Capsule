// What is left of the hit points of the unit of a player: a number, in a ring when there is room for it.
// In the functions that change it, `this` is what is shown, and `unit` is the position of the unit in the battle.

fn new_battle_health(settings, layer) {
    let rings = [];
    let core = ();
    if "ring" in settings {
        for turn in settings.ring.turns {
            rings.push(gauge_put(layer, settings.scene, settings.ring.last, settings.place));
        }
        core = gauge_put(layer, settings.scene, settings.core, settings.place);
    }
    let digits = [];
    for place in settings.digits.places {
        digits.push(gauge_put(layer, settings.scene, settings.digits.first, settings.place));
    }
    #{
        settings: settings,
        rings: rings,
        core: core,
        back: gauge_put(layer, settings.scene, settings.back.piece, settings.place),
        digits: digits,
        slide: new_battle_slide(settings.slide),
        shown: (),
        aim: (),
        pace: 1,
        spin: 0.0,
        count: 0,
    }
}

// Shows the hit points of a unit, or lets what is shown go away when it has been defeated.
fn health_update(screen, unit) {
    let stance = this.slide.slide_follow(screen, unit);
    this.health_show(stance != ());
    if stance == () {
        return;
    }
    if this.slide.is_new {
        this.shown = ();
    }
    this.count += 1;
    if this.slide.slide_is_of(screen, unit) {
        this.health_count(screen.battle.units[unit].health.to_int());
    }
    let left = health_left(this.aim, screen.battle.units[unit].maximum_health);
    let is_lit = left <= this.settings.low && (this.count / this.settings.blink) % 2 == 0;
    if this.core != () {
        this.health_draw_ring(left, stance);
    }
    this.health_draw_back(is_lit, stance);
    this.health_write(is_lit, stance);
}

fn health_show(is_shown) {
    for part in this.rings + this.digits + [this.back] {
        part.visible = is_shown;
    }
    if this.core != () {
        this.core.visible = is_shown;
    }
}

fn health_count(health) {
    if this.shown == () {
        this.shown = health;
        this.aim = health;
    }
    let gap = abs(health - this.shown);
    if this.aim != health {
        this.aim = health;
        this.pace = if gap > this.settings.slow_gap { gap / this.settings.slow_gap + 1 } else { 1 };
    }
    let step = min(gap, this.pace);
    this.shown = if health > this.shown { this.shown + step } else { this.shown - step };
}

// Puts a part at a place of what is shown.
fn health_place(part, place, stance) {
    let origin = this.settings.place;
    part.place(origin[0] + place[0] + stance.x, origin[1] + place[1] * stance.height, origin[2] + place[2]);
    part.height = stance.height;
    part.turn_y = this.settings.turn;
}

fn health_draw_ring(left, stance) {
    let ring = this.settings.ring;
    let step = min((ring.steps * left).to_int(), ring.steps);
    if left < 1.0 {
        this.spin += 360.0 / ((ring.spin_ticks * left).to_int() + ring.fewest_spin_ticks);
    }
    let paint = health_colour(ring.colour, left);
    let shade = health_colour(ring.shade, left);
    for number in 0..this.rings.len() {
        let part = this.rings[number];
        part.visible = this.aim > 0;
        part.piece = ring.last - step;
        part.paint(paint[0], paint[1], paint[2]);
        part.shade(shade[0], shade[1], shade[2]);
        this.health_place(part, [0.0, 0.0, 0.0], stance);
        part.turn_x = this.spin + ring.turns[number];
    }
    let glow = health_colour(this.settings.core_colour, left);
    this.core.paint(glow[0], glow[1], glow[2]);
    this.core.shade(glow[0], glow[1], glow[2]);
    this.health_place(this.core, [0.0, 0.0, 0.0], stance);
}

fn health_draw_back(is_lit, stance) {
    let settings = this.settings.back;
    let back = if is_lit { settings.lit } else { settings.dark };
    this.back.paint(back.colour[0], back.colour[1], back.colour[2]);
    this.back.opacity = back.opacity;
    this.health_place(this.back, [0.0, 0.0, settings.depth], stance);
}

fn health_write(is_lit, stance) {
    let settings = this.settings.digits;
    let digits = min(max(this.shown, 0), settings.most).to_string();
    for position in 0..this.digits.len() {
        let digit = this.digits[position];
        digit.visible = position < digits.len();
        if digit.visible {
            let piece = if position == 0 { settings.first } else { settings.others };
            digit.piece = if is_lit { piece + settings.lit } else { piece };
            digit.look = parse_int(digits.sub_string(position, 1));
            this.health_place(digit, settings.places[position], stance);
            digit.width = settings.size;
            digit.height = settings.size * stance.height;
        }
    }
}

// A colour between the one of a unit without hit points and the one of a unit that has them all.
fn health_colour(colours, left) {
    let mixed = [];
    for channel in 0..3 {
        mixed.push(colours.empty[channel] + (colours.full[channel] - colours.empty[channel]) * left);
    }
    mixed
}
