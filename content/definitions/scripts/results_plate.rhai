// Whose results a view shows: a number, and the name if the player has one.

// `about` has the port of the player and the name, or nothing.
fn results_put_plate(settings, layer, about) {
    let plate = settings.plate;
    let place = plate.place;
    put_stretched(layer, settings, plate.piece, place, [1.0, 1.0]);
    put_stretched(layer, settings, plate.players[about.port], plate_shifted(place, plate.number_shift), [1.0, 1.0]);
    if about.name != () && about.name != "" {
        let name = layer.write(plate.letters.texts, about.name);
        let place = plate_shifted(place, plate.name_shift);
        name.stance = "upright";
        name.size = plate.letters.size;
        name.advance = plate.letters.advance;
        name.colour = plate.letters.colour;
        name.x = place[0];
        name.y = place[1];
        name.z = place[2];
    }
}

fn plate_shifted(place, shift) {
    [place[0] + shift[0], place[1] + shift[1], place[2] + shift[2]]
}
