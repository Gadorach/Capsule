// What a part of a borg is, made of the letters of a picture.

// Puts the words, the letter of the colour, the number of the borg and the letter of the part on a flat layer.
fn add_crystal_label(screen, layer, thing) {
    let label = screen.values.label;
    let layout = label.layout;
    let left = layout.place[0];
    let top = layout.place[1];
    label_add(layer, label, layout.words, left, top);
    label_add(layer, label, label_letter(label, label.colours[thing.colour], label.letters), left + layout.colour, top);
    let number = padded(screen.definitions("tables").borg_list[thing.borg], label.digit.count, "0");
    for index in 0..label.digit.count {
        let digit = parse_int(number.sub_string(index, 1));
        let x = left + layout.digits + label.digit.step * index;
        label_add(layer, label, label_letter(label, digit, label.digits), x, top);
    }
    label_add(layer, label, label_letter(label, thing.part - 1, label.letters), left + layout.part, top);
}

// Where a letter is in the picture.
fn label_letter(label, index, top) {
    [label.letter[0] * index, top, label.letter[0], label.letter[1]]
}

fn label_add(layer, label, area, x, y) {
    let letter = layer.picture(label.picture, area);
    letter.x = x;
    letter.y = -y;
}
