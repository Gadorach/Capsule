// The code of a part of a borg, made of letters of the disc.
// `settings` tells where the figures and the letters of the parts are in the table of these letters.

// The letter of the colour, the number of the borg and the letter of the part.
fn crystal_code(screen, thing, settings) {
    let tables = screen.definitions("tables");
    let letters = tables.crystal_letters.rows;
    let code = screen.translate(letters[stock_limits(screen).colours.index_of(thing.colour)].text);
    let number = tables.borg_list[thing.borg];
    for unit in [100, 10, 1] {
        code += screen.translate(letters[settings.first_digit + number / unit % 10].text);
    }
    code + crystal_letter(screen, thing, settings)
}

// The letter of the part.
fn crystal_letter(screen, thing, settings) {
    let letters = screen.definitions("tables").crystal_letters.rows;
    screen.translate(letters[settings.first_part + thing.part - 1].text)
}
