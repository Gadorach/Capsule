// Some rewards side by side, each with its borg, one of which is chosen.
// In the functions that change them, `this` is all of them.

fn new_mode_offers(screen, offers, settings) {
    let borgs = screen.definitions("borgs");
    let layer = screen.layer();
    layer.light_with(settings.lights);
    layer.sorted = true;
    layer.look([0.0, settings.height, settings.distance], [0.0, settings.height, 0.0], settings.field_of_view);
    let first = offers[0].kind;
    let has_kinds = offers.some(|offer| offer.kind != first);
    let shown = [];
    for (offer, index) in offers {
        let unit = offer.unit;
        let borg = borgs[unit.borg];
        shown.push(#{
            actor: layer.borg(unit.borg, unit.colour, settings.clip, settings.rules),
            told: offer_told(screen, borg, offer, has_kinds, settings.cost),
            // How far it is from the middle, in places.
            side: index - (offers.len() - 1) / 2.0,
            sheet: borg.sheet,
            poses: settings.pose in borg.sequences,
            size: settings.size.aside,
        });
    }
    #{ shown: shown }
}

// What the bubble tells of an offer: the name of its borg, its energy and its level, and what the offer is.
fn offer_told(screen, borg, offer, has_kinds, cost) {
    let told = screen.translate(cost);
    told.replace("{0}", borg.energy_cost[offer.unit.colour].to_string());
    told.replace("{1}", (offer.unit.level + 1).to_string());
    let kinds = mode_common(screen).texts.kinds;
    [screen.translate(borg.name), told, if has_kinds { screen.translate(kinds[offer.kind]) } else { "" }]
}

// The chosen borg comes nearer and turns.
fn offers_draw(chosen, is_choosing, settings) {
    for index in 0..this.shown.len() {
        let is_chosen = index == chosen;
        let size = if is_chosen { settings.size.chosen } else { settings.size.aside };
        this.shown[index].size += (size - this.shown[index].size) * settings.size.share;
        let shown = this.shown[index];
        let actor = shown.actor;
        actor.size = shown.sheet.size * shown.size;
        // A borg that its sheet lowers goes down less here, where the bubble would hide it.
        let rise = shown.sheet.rise * if shown.sheet.rise < 0.0 { settings.sinking } else { 1.0 };
        actor.place(settings.step * shown.side, rise * shown.size, 0.0);
        actor.turn_y = if is_chosen && is_choosing { actor.turn_y + settings.turn } else { 0.0 };
    }
}

// The borg that is taken strikes its pose.
fn offer_poses(chosen, settings) {
    if this.shown[chosen].poses {
        this.shown[chosen].actor.play(settings.pose);
    }
}
