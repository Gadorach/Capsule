// The list of the collection: its borgs, its order and its lines.
// In the functions that change it, `this` is the list.

fn new_collection_list(screen, layer, words, known) {
    let entries = collection_entries(screen, known);
    let count = 1;
    for (entry, index) in entries {
        if entry.is_known {
            count = index + 1;
        }
    }
    let list = #{ entries: entries, count: count, first: 0, chosen: 0, order: 0, lines: [] };
    list.collection_fit(screen, layer, words);
    list
}

// Makes as many lines as the picture has room for, the bar staying on the same borg.
fn collection_fit(screen, layer, words) {
    for line in this.lines {
        for part in line.parts.values() {
            layer.remove(part.actor);
        }
        words.remove(line.name);
    }
    this.lines = [];
    let settings = screen.values.list;
    let names = words.held(screen.values.names.hold);
    let rows = screen.definitions("tables")[settings.table].rows;
    for line in 0..lines_seen(layer, settings.count, settings.sight, settings.step) {
        this.lines.push(new_collection_line(layer, names, settings, rows, settings.step * line));
    }
    let position = this.first + this.chosen;
    this.first = first_seen(this.first, position, this.count, this.lines.len());
    this.chosen = position - this.first;
}

// Every borg by its number, those never seen included.
fn collection_entries(screen, known) {
    let tables = screen.definitions("tables");
    let borgs = screen.definitions("borgs");
    let affinities = screen.definitions("affinities").ids;
    let unknown = screen.values.list.unknown;
    let unknown_name = screen.translate(tables.unknown_borg.rows[0].text);
    let entries = [];
    for (row, index) in tables.borg_list.rows {
        let definition = borgs[row.borg];
        // The last number of the list stands for what no player can own.
        if definition == () {
            continue;
        }
        let key = (index + 1).to_string();
        let entry = #{
            borg: row.borg,
            number: index + 1,
            is_owned: key in known.owned,
            is_known: key in known.owned || key in known.seen,
            name: unknown_name,
            affinity: unknown.affinity,
            rarity: unknown.rarity,
        };
        if entry.is_known {
            entry.name = screen.translate(definition.name);
            entry.affinity = affinities.index_of(definition.affinity);
            entry.rarity = definition.rarity.normal;
        }
        entries.push(entry);
    }
    entries
}

// A line of the list, lower than the first one.
fn new_collection_line(layer, words, settings, rows, lower) {
    let line = #{ parts: #{}, name: words.write("messages", "") };
    for row in rows {
        let kind = settings.kinds[row.kind - settings.first_kind];
        let around = layer.held(settings.holds[kind]);
        around = if kind in settings.reaching { around.fitted("reaching") } else { around };
        let actor = put_straight(around, "list", row.piece, [row.place[0], row.place[1] + lower, row.place[2]]);
        actor.visible = kind != settings.hidden;
        line.parts[kind] = #{ actor: actor, piece: row.piece, depth: row.place[2] };
    }
    line
}

// The borg under the bar.
fn collection_chosen() {
    this.entries[this.first + this.chosen]
}

// Shows the borgs from the first line on, the names being further than usual.
fn collection_show(screen, shift) {
    let values = screen.values;
    for index in 0..this.lines.len() {
        let entry = this.entries[this.first + index];
        let is_chosen = index == this.chosen;
        this.lines[index].line_show(values.list, entry, is_chosen);
        this.lines[index].line_write(values.names, entry, is_chosen, [shift, values.names.step * index]);
    }
}

// Shows what a borg is on a line, which `this` is.
fn line_show(settings, entry, is_chosen) {
    let parts = this.parts;
    for kind in parts.keys() {
        if kind != "plate" {
            let part = parts[kind];
            part.actor.size = if is_chosen { settings.chosen_size } else { 1.0 };
            part.actor.z = part.depth + if is_chosen { settings.chosen_depth } else { 0.0 };
        }
    }
    parts.number.actor.look = if is_chosen { 1 } else { 0 };
    parts.owned.actor.visible = entry.is_owned;
    parts.affinity.actor.piece = parts.affinity.piece + entry.affinity;
    parts.affinity.actor.look = if is_chosen { 1 } else if entry.is_known { 0 } else { 2 };
    parts.rarity.actor.visible = entry.is_known;
    if entry.is_known {
        parts.rarity.actor.piece = parts.rarity.piece + entry.rarity;
    }
    let number = entry.number;
    for kind in settings.digits {
        parts[kind].actor.look = number % 10;
        number /= 10;
    }
}

// Writes the name of a borg on a line, which `this` is, at some distance from the first place.
fn line_write(settings, entry, is_chosen, distance) {
    let name = this.name;
    let size = if is_chosen { settings.chosen.size } else { settings.size };
    let state = if is_chosen { "chosen" } else if entry.is_known { "known" } else { "unknown" };
    let higher = if is_chosen { settings.chosen.higher } else { 0.0 };
    name.write(entry.name);
    name.size = size / settings.usual_size;
    name.advance = size;
    name.colour = settings.colours[state];
    name.x = settings.place[0] + distance[0];
    name.y = higher - settings.place[1] - distance[1];
}

// Sorts the borgs, the chosen one staying under the bar.
fn collection_sort(screen, field) {
    let settings = screen.definitions("tables").sorting;
    let unknown = screen.values.list.unknown;
    let chosen = this.collection_chosen().number;
    let keys = [];
    for index in 0..this.count {
        let entry = this.entries[index];
        // The number decides between those that are the same, then tells which borg it is.
        let place = sortable_number(settings, entry.number * this.count + index, false);
        keys.push(collection_key(settings, entry, field, unknown) + place);
    }
    keys.sort();
    let sorted = [];
    let position = 0;
    for (key, index) in keys {
        let entry = this.entries[sorted_number(settings, key) % this.count];
        if entry.number == chosen {
            position = index;
        }
        sorted.push(entry);
    }
    for index in 0..this.count {
        this.entries[index] = sorted[index];
    }
    this.first = position - this.chosen;
    this.collection_keep_inside();
}

// What sorts a borg before its number does, those never seen being the last ones.
fn collection_key(settings, entry, field, unknown) {
    switch field {
        "name" => if entry.is_known {
            sortable_number(settings, 0, false) + sortable_name(settings, entry.name, false)
        } else {
            sortable_number(settings, 1, false)
        },
        "affinity" => sortable_number(settings, entry.affinity, false),
        // The rarest ones come first, their number being just under the one of those never seen.
        "rarity" => {
            let rank = if entry.is_known { unknown.rarity - 1 - entry.rarity } else { unknown.rarity };
            sortable_number(settings, rank, false)
        }
        _ => "",
    }
}

// Changes the first line shown when the lines go out of the list, the bar staying on the same borg.
fn collection_keep_inside() {
    let first = max(min(this.first, this.count - this.lines.len()), 0);
    this.chosen += this.first - first;
    this.first = first;
}

// Moves the bar, line by line or page by page, and tells whether it has moved.
fn collection_move(screen) {
    let lines = this.lines.len();
    let position = this.first + this.chosen;
    let end = this.count - 1;
    if screen.repeated("down") {
        this.collection_go_to(if position >= end { 0 } else { position + 1 });
    } else if screen.repeated("up") {
        this.collection_go_to(if position == 0 { end } else { position - 1 });
    } else if screen.repeated("right") {
        if position >= end {
            this.collection_go_to(0);
        } else {
            this.first += lines;
            this.chosen = min(position + lines, end) - this.first;
            this.collection_keep_inside();
        }
    } else if screen.repeated("left") {
        if position == 0 {
            this.collection_go_to(end);
        } else if this.first < lines {
            this.first = 0;
            this.chosen = max(position - lines, 0);
        } else {
            this.first -= lines;
        }
    }
    this.first + this.chosen != position
}

// Puts the bar on a borg, the lines moving only when it is out of them.
fn collection_go_to(position) {
    let lines = this.lines.len();
    if position < this.first {
        this.first = position;
    } else if position >= this.first + lines {
        this.first = position - lines + 1;
    }
    this.chosen = position - this.first;
}
