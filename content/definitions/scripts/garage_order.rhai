// The order of a list, and the kind of borgs it shows.
// In the functions that change it, `this` is the list.

// Finds what the list shows: the positions of the things of a kind, in order.
// `things` is what the player owns, and `kind` the kind of borgs shown, or nothing for all of them.
fn order_fill(screen, things) {
    let borgs = screen.definitions("borgs");
    let sorting = screen.definitions("tables").sorting;
    let keys = [];
    for (thing, index) in things {
        if this.kind != () && borgs[thing.borg].affinity != this.kind {
            continue;
        }
        keys.push(order_key(screen, this.orders, thing, this.page) + sortable_number(sorting, index, false));
    }
    keys.sort();
    this.entries = keys.map(|key| sorted_number(sorting, key));
}

// What sorts a thing: every field of the order, one after the other.
fn order_key(screen, orders, thing, page) {
    let settings = screen.definitions("tables").sorting;
    let key = "";
    for order in orders {
        if order[0] == "name" {
            key += sortable_name(settings, thing_name(screen, thing, page), order[1]);
        } else {
            key += sortable_number(settings, order_field(screen, thing, page, order[0]), order[1]);
        }
    }
    key
}

// A field of a thing, as a number.
fn order_field(screen, thing, page, field) {
    let colours = stock_limits(screen).colours;
    switch field {
        "borg" => {
            let numbers = screen.definitions("tables").borg_list;
            // A borg that is in no list comes after all the others.
            let number = if thing.borg in numbers { numbers[thing.borg] } else { numbers.rows.len() + 1 };
            let part = if page == "crystals" { thing.part } else { 0 };
            (number * 256 + part) * 256 + colours.index_of(thing.colour)
        }
        "number" => thing.number,
        "level" => if page == "crystals" {
            0
        } else {
            let settings = screen.values.list;
            (thing.level * settings.level_share + thing.experience) << settings.spare_bits >> settings.spare_bits
        },
        "energy" => screen.definitions("borgs")[thing.borg].energy_cost[thing.colour],
        "rarity" => screen.definitions("borgs")[thing.borg].rarity[thing.colour],
    }
}

// Name of a borg, or of a part of a borg: its colour, its number and its own letter.
fn thing_name(screen, thing, page) {
    if page != "crystals" {
        return screen.translate(screen.definitions("borgs")[thing.borg].name);
    }
    let name = screen.translate(screen.definitions("tables").crystal_name.rows[0].text);
    name + crystal_code(screen, thing, screen.values.list.crystal)
}

// Sorts by a field first, or turns its order when it already comes first.
fn order_choose(order) {
    if this.orders[0][0] == order[0] {
        this.orders[0][1] = !this.orders[0][1];
    } else {
        this.orders.insert(0, order);
        this.orders.pop();
    }
}
