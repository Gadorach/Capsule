// Numbers and names put in the texts.

// A number with signs before it up to a length.
fn padded(number, length, sign) {
    let written = number.to_string();
    while written.len() < length {
        written = sign + written;
    }
    written
}

// Puts a text in the place another one keeps for it.
fn filled(text, part) {
    let index = text.index_of("%s");
    if index < 0 { text } else { text.sub_string(0, index) + part + text.sub_string(index + 2) }
}
