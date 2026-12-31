// Texts whose order is the one of the lists of the disc, in place of numbers and names.

// A number that sorts as a text, the largest first when it is asked for.
fn sortable_number(settings, number, is_reversed) {
    (settings.base + if is_reversed { settings.base - 1 - number } else { number }).to_string()
}

// The number at the end of what has been sorted.
fn sorted_number(settings, key) {
    parse_int(key.sub_string(-settings.base.to_string().len())) - settings.base
}

// A name that sorts like on the disc, the last one first when it is asked for.
fn sortable_name(settings, name, is_reversed) {
    let key = "";
    for letter in name.to_chars() {
        let sign = letter.to_string();
        key += if sign in settings.early_signs { settings.early_signs[sign] } else { sign };
    }
    // The shortest of two names that begin in the same way comes first.
    key += "\t";
    if !is_reversed {
        return key;
    }
    let turned = "";
    for letter in key.to_chars() {
        turned += (settings.last_sign - letter.to_int()).to_letter();
    }
    turned
}
