// What the unit of a player can still shoot, in a corner of its view.
// In the functions that change it, `this` is the weapons, or one of them.
// Each one has the settings: handing them over at every step would copy them all.

fn new_battle_weapons(settings, layer) {
    let slots = [];
    for slot in settings.slots {
        slots.push(#{ settings: settings, slot: slot, place: slot.place, kind: (), parts: #{}, digits: [], placed: (), shown: (), turning: 0, angle: 0.0, step: 0.0, empty_ticks: 0, full_ticks: 0 });
    }
    #{ settings: settings, layer: layer, slide: new_battle_slide(settings.slide), slots: slots }
}

// `unit` is the position of the unit in the battle.
fn weapons_update(screen, unit) {
    let stance = this.slide.slide_follow(screen, unit);
    let weapons = screen.battle.units[unit].weapons;
    let ammunition = screen.battle.units[unit].ammunition;
    for position in 0..this.slots.len() {
        let charge = weapon_charge(this.slots[position].slot.buttons, weapons);
        let kind = weapon_kind(this.slots[position].slot.buttons, weapons, ammunition, charge != ());
        // A borg can turn into another one, whose weapons are not the same.
        if this.slide.is_new || this.slots[position].kind != kind {
            this.weapons_build(position, kind);
        }
        this.slots[position].weapon_show(stance != ());
        if stance != () && this.slots[position].parts.len() > 0 {
            this.slots[position].weapon_update(ammunition, charge, stance);
        }
    }
}

// Puts the pieces of a weapon, which depend on what the borg can do with it.
fn weapons_build(position, kind) {
    let settings = this.settings;
    let slot = this.slots[position].slot;
    for part in this.slots[position].weapon_actors() {
        this.layer.remove(part);
    }
    let parts = #{};
    let digits = [];
    if kind != () {
        for name in settings.kinds[kind].keys() {
            let piece = if name == "chamber" { slot.chamber } else { settings.kinds[kind][name].piece };
            parts[name] = #{
                actor: gauge_put(this.layer, settings.scene, piece, slot.place),
                place: settings.kinds[kind][name].place,
            };
        }
        if "bar" in parts {
            for digit in settings.digits.places {
                digits.push(gauge_put(this.layer, settings.scene, settings.digits.piece, slot.place));
            }
        }
    }
    this.slots[position].kind = kind;
    this.slots[position].parts = parts;
    this.slots[position].digits = digits;
    this.slots[position].placed = ();
    this.slots[position].shown = ();
    this.slots[position].turning = 0;
    this.slots[position].angle = 0.0;
    this.slots[position].step = 0.0;
    this.slots[position].empty_ticks = 0;
    this.slots[position].full_ticks = 0;
}

// What the borg does with a weapon, or nothing: the first of the buttons that does something decides.
fn weapon_kind(buttons, weapons, ammunition, is_charged) {
    for button in buttons {
        if !(button in weapons) {
            continue;
        }
        if button in ammunition && ammunition[button].maximum > 0 {
            return if is_charged { "counted_charged" } else { "counted" };
        }
        if weapons[button].is_usable {
            return if is_charged { "charged" } else { "plain" };
        }
    }
    if is_charged { "charged" }
}

// How much of the strong attack of a weapon is gathered, or nothing when none of its buttons has one.
fn weapon_charge(buttons, weapons) {
    for button in buttons {
        if button in weapons && weapons[button].charge != () {
            return weapons[button].charge;
        }
    }
}

fn weapon_actors() {
    this.parts.values().map(|part| part.actor) + this.digits
}

fn weapon_show(is_shown) {
    for part in this.weapon_actors() {
        part.visible = is_shown;
    }
}

fn weapon_update(ammunition, charge, stance) {
    let is_lit = false;
    if this.digits.len() > 0 {
        let ammunition = ammunition[this.slot.buttons[0]];
        this.weapon_count(ammunition);
        let is_dark = this.empty_ticks / this.settings.blink % 2 == 1;
        is_lit = this.empty_ticks > 0 && !is_dark;
        this.weapon_write(is_dark);
        this.parts.bar.actor.visible = !is_dark;
        this.parts.dark_bar.actor.visible = is_dark;
        let used = weapon_used(ammunition);
        for bar in [this.parts.bar.actor, this.parts.dark_bar.actor] {
            bar.play(0);
            bar.speed = 0.0;
            bar.frame = used;
        }
    }
    let back = if is_lit { this.settings.back.lit } else { this.settings.back.dark };
    let painted = this.parts.back.actor;
    painted.paint(back.colour[0], back.colour[1], back.colour[2]);
    painted.opacity = back.opacity;
    if this.placed != stance {
        this.placed = stance;
        this.weapon_place_all(stance);
    }
    if this.parts.contains("chamber") {
        this.parts.chamber.actor.turn_z = this.settings.turn + this.angle;
    }
    if this.parts.contains("charge") {
        this.weapon_gather(charge, stance.height);
    }
}

fn weapon_place_all(stance) {
    for part in this.parts.values() {
        this.weapon_place(part.actor, part.place, stance);
    }
    for position in 0..this.digits.len() {
        let digit = this.digits[position];
        this.weapon_place(digit, this.settings.digits.places[position], stance);
        digit.width = this.settings.digits.size;
        digit.height = this.settings.digits.size * stance.height;
    }
}

// Shows how much of the strong attack is gathered: a light comes with the first part of it, and a mark beats once it is ready.
fn weapon_gather(charge, height) {
    this.parts.charge.actor.look = charge;
    if this.parts.contains("light") {
        this.parts.light.actor.visible = charge > 0.0;
    }
    let mark = this.parts.mark.actor;
    mark.visible = charge >= 1.0;
    if !mark.visible {
        this.full_ticks = 0;
        return;
    }
    let look = this.settings.mark;
    let size = look.size.middle + look.size.swing * cos((look.turn * this.full_ticks).to_radians());
    mark.width = size;
    mark.height = size * height;
    mark.look = look.looks[this.full_ticks / look.blink % 2];
    this.full_ticks += 1;
}

// Puts a part at a place of the weapon, which may lean.
fn weapon_place(part, place, stance) {
    let lean = this.settings.turn.to_radians();
    let x = place[0] + stance.x;
    let y = place[1] * stance.height;
    part.x = this.place[0] + x * cos(lean) - y * sin(lean);
    part.y = this.place[1] + x * sin(lean) + y * cos(lean);
    part.z = this.place[2] + place[2];
    part.height = stance.height;
    part.turn_z = this.settings.turn;
}

// The chamber turns one way after a shot, and the other way while the shots come back.
fn weapon_count(ammunition) {
    let count = ammunition.count;
    if this.shown != count {
        let has_shot = this.shown != () && if ammunition.reloads == "one_by_one" { count < this.shown } else { count < ammunition.maximum };
        if has_shot {
            this.turning = this.settings.shot_ticks;
        }
        this.shown = count;
    }
    let reloads = ammunition.reload > 0.0;
    let waits = ammunition.reloads == "when_empty" && this.turning > 0;
    this.empty_ticks = if count == 0 && !waits { this.empty_ticks + 1 } else { 0 };
    if this.turning > 0 {
        this.turning -= 1;
        this.step = this.settings.chamber_turn;
    } else if reloads {
        this.step = -this.settings.chamber_turn;
    } else if this.angle == 0.0 {
        this.step = 0.0;
    }
    this.angle = (this.angle + this.step) % 360.0;
}

// Share of the shots that have not come back yet.
fn weapon_used(ammunition) {
    if ammunition.reloads == "when_empty" && ammunition.count == 0 {
        1.0 - ammunition.reload
    } else {
        1.0 - (ammunition.count + ammunition.reload) / ammunition.maximum
    }
}

fn weapon_write(is_dark) {
    let look = this.settings.digits;
    let digits = min(this.shown, look.most).to_string();
    for position in 0..this.digits.len() {
        let digit = this.digits[position];
        digit.visible = position < digits.len();
        if digit.visible {
            digit.piece = if is_dark { look.dark_piece } else { look.piece };
            digit.look = parse_int(digits.sub_string(digits.len() - 1 - position, 1));
        }
    }
}
