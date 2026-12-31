// The plate that names a force and the one that tells its energy.
// In the functions that change them, `this` is one of them, whose parts move together.

// The number of a force and its name, whose letters come from a file of texts.
fn new_force_label(layer, scene, texts, settings, place) {
    let label = new_parts(layer, scene, place);
    label.number = settings.number;
    label.look = settings.name;
    label.plate = label.parts_put(settings.number.piece, [0.0, 0.0, 0.0]);
    let name = settings.name;
    label.name = label.parts_add(layer.write(texts, ""), name.place);
    label.name.stance = "upright";
    label.name.colour = name.colour;
    label
}

// Shows a number from its first digit, or none.
fn label_shows(number, name) {
    this.parts_cut(2);
    this.name.write(name);
    fit_name(this.name, this.look, this.look.room);
    if number == () {
        return;
    }
    let settings = this.number;
    this.parts_put(settings.sign.piece, settings.sign.place);
    for (look, place) in figures(number, settings.most) {
        let digit = this.parts_put(settings.digit.piece, settings.digit.places[place]);
        digit.look = look;
    }
}

// The energy of a force, in the middle of a plate that leans.
fn new_force_price(layer, scene, settings, place) {
    let price = new_parts(layer, scene, place);
    price.settings = settings.cost;
    let plate = price.parts_put(settings.cost.piece, [0.0, 0.0, 0.0]);
    plate.turn_z = settings.cost.turn;
    price
}

// Shows an energy, or that nobody knows it.
fn price_shows(cost) {
    this.parts_cut(1);
    let settings = this.settings;
    let looks = if cost == () { settings.unknown } else { figures(cost, settings.most) };
    this.parts_write(looks, settings.digit, settings.turn);
}
