// The lists of the garage: the borgs at hand, those put away and the parts of borgs.
// In these functions, `this` is the garage.

// What the player owns that each list shows.
fn list_things() {
    switch this.page {
        "roster" => this.kept.owned,
        "warehouse" => this.kept.stored,
        "crystals" => this.kept.crystals,
    }
}

// Builds the list of the page.
fn list_open(screen) {
    let settings = screen.values.list;
    let layer = this.frame_layer;
    let page = settings.pages[this.page];
    let list = #{ page: this.page, kind: (), first: 0, chosen: 0, entries: [], tick: 0, info: settings.first_info[this.page] };
    list.orders = this.orders;
    list.background = [];
    if this.page == "roster" {
        for part in settings.background {
            list.background.push(put_straight(list_side(layer, settings, part), "deck", part.piece, part.place));
        }
    }
    list.headings = [];
    for (part, index) in settings.headings {
        let is_crystals = index == settings.crystal_heading && this.page == "crystals";
        let actor = put_straight(list_side(layer, settings, part), "deck", if is_crystals { part.piece + 1 } else { part.piece }, part.place);
        actor.look = page;
        list.headings.push(actor);
    }
    list.lines = [];
    for line in 0..lines_seen(layer, settings.lines[this.page], settings.sight, settings.step) {
        list.lines.push(new_line(layer, settings, settings.step * line, page));
    }
    list.arrows = new_arrows(layer, settings.arrows, [0.0, 0.0, 0.0]);
    list.bar = put_straight(layer.held(settings.bar.hold), "deck", settings.bar.piece, settings.bar.place);
    list.count = new_list_count(layer.held(settings.count.hold), settings.count, page);
    list.panel = if this.page == "crystals" { new_crystal_panel(layer.held(settings.crystal.hold), settings.crystal) };
    this.list = list;
    this.list_fill(screen);
}

// Builds the list again for a window of another shape, the bar staying on the same thing.
fn list_fit(screen) {
    let list = this.list;
    if list == () {
        return;
    }
    this.list_close();
    this.list_open(screen);
    for name in ["kind", "entries", "tick", "info", "chosen"] {
        this.list[name] = list[name];
    }
    this.list.first = first_seen(list.first, list.chosen, list.entries.len(), this.list.lines.len());
    this.list_show(screen);
}

// Where a part of the frame goes on a picture of another shape: with a side, or with both of them.
fn list_side(layer, settings, part) {
    let layer = layer.held(part.hold);
    if "opens" in part { layer.opened(settings.seam) } else { layer }
}

// Two arrows that blink, the second one upside down.
fn new_arrows(layer, settings, from) {
    let arrows = [];
    for (place, index) in settings.places {
        let arrow = put_straight(layer.held(settings.holds[index]), "deck", settings.piece, [from[0] + place[0], from[1] + place[1], from[2] + place[2]]);
        arrow.turn_z = 180.0 * index;
        arrow.visible = false;
        arrows.push(arrow);
    }
    arrows
}

// The kind of borgs shown, and how many there are.
fn new_list_count(layer, settings, page) {
    let count = #{ digits: [] };
    count.kind = put_straight(layer, "deck", settings.every_kind, settings.kind.place);
    count.kind.size = settings.kind.size;
    count.kind.look = page;
    count.label = put_straight(layer, "deck", settings.label.piece, settings.label.place);
    count.label.look = page;
    for x in settings.digit.places {
        count.digits.push(put_straight(layer, "deck", settings.digit.piece, [x, settings.digit.height, settings.digit.depth]));
    }
    count
}

// What tells what the parts of a borg make.
fn new_crystal_panel(layer, settings) {
    let panel = #{ plate: put_straight(layer, "deck", settings.panel.piece, settings.panel.place), lines: [], shown: () };
    for height in settings.line.heights {
        panel.lines.push(list_text(layer, settings.line, [settings.line.x, height, settings.line.depth]));
    }
    panel.colour = put_straight(layer, "deck", settings.colour.piece, [settings.line.x, settings.line.heights[1], settings.line.depth]);
    panel.colour.size = settings.colour.size;
    panel
}

// Takes the list away.
fn list_close() {
    let list = this.list;
    if list == () {
        return;
    }
    // The next list keeps the order the player has chosen.
    this.orders = list.orders;
    let things = list.background + list.headings + list.arrows + [list.bar, list.count.kind, list.count.label] + list.count.digits;
    for line in list.lines {
        things += [line.plate, line.button, line.fresh, line.colour, line.rarity, line.kind, line.name];
        for digits in line.numbers {
            things += digits;
        }
    }
    if list.panel != () {
        things += [list.panel.plate, list.panel.colour] + list.panel.lines;
    }
    for thing in things {
        this.frame_layer.remove(thing);
    }
    this.list = ();
}

// Finds what the list shows after a change, and shows it.
fn list_fill(screen) {
    this.list.order_fill(screen, this.list_things());
    this.list_show(screen);
}

// The thing under the bar, or nothing.
fn list_chosen() {
    let entries = this.list.entries;
    if this.list.chosen < entries.len() {
        this.list_things()[entries[this.list.chosen]]
    }
}

// Writes the lines.
fn list_show(screen) {
    let settings = screen.values.list;
    let borgs = screen.definitions("borgs");
    let kinds = screen.definitions("affinities").ids;
    let things = this.list_things();
    let slots = this.forces[this.force].slots;
    let list = this.list;
    for (line, index) in list.lines {
        let position = list.first + index;
        if position >= list.entries.len() {
            line.line_clear();
            continue;
        }
        let thing = things[list.entries[position]];
        let borg = borgs[thing.borg];
        line.line_show(settings, #{
            number: position + 1,
            is_chosen: position == list.chosen,
            is_new: thing.is_new,
            is_crystal: this.page == "crystals",
            is_in_force: this.page == "roster" && thing.number in slots,
            info: list.info,
            name: thing_name(screen, thing, this.page),
            colour: thing.colour,
            rarity: borg.rarity[thing.colour],
            kind: kinds.index_of(borg.affinity),
            energy: borg.energy_cost[thing.colour],
            level: if "level" in thing { thing.level + 1 } else { 0 },
        });
    }
    list.headings[settings.info_heading].piece = settings.info[list.info];
    list.bar.visible = !list.entries.is_empty();
    list.bar.y = settings.bar.place[1] + settings.step * (list.chosen - list.first);
    this.list_show_count(settings.count, list, kinds);
    if list.panel != () {
        this.list_show_crystal(screen, settings.crystal, list.panel);
    }
}

fn list_show_count(settings, list, kinds) {
    list.count.kind.piece = if list.kind == () { settings.every_kind } else { settings.first_kind + kinds.index_of(list.kind) };
    let written = padded(list.entries.len(), list.count.digits.len(), " ");
    for (digit, index) in list.count.digits {
        let figure = written.sub_string(index, 1);
        digit.visible = figure != " ";
        if digit.visible {
            digit.look = parse_int(figure) + settings.digit.looks * list.count.label.look;
        }
    }
}

// Tells how many parts make the borg of the chosen one.
fn list_show_crystal(screen, settings, panel) {
    let thing = this.list_chosen();
    for line in panel.lines {
        line.visible = thing != ();
    }
    panel.colour.visible = thing != () && thing.colour in screen.values.list.line.colour.pieces;
    if thing == () {
        return;
    }
    let tables = screen.definitions("tables");
    let texts = tables.crystal_panel.rows;
    let needed = if thing.borg in tables.borg_recipes { tables.borg_recipes[thing.borg].parts } else { 0 };
    let count = screen.translate(tables.crystal_letters.rows[settings.first_digit + needed].text);
    let name = screen.translate(screen.definitions("borgs")[thing.borg].name);
    panel.lines[0].write(filled(screen.translate(texts[0].text), count));
    let sentence = screen.translate(texts[if panel.colour.visible { 2 } else { 1 }].text);
    panel.lines[1].write(filled(sentence, name));
    if panel.colour.visible {
        panel.colour.piece = screen.values.list.line.colour.pieces[thing.colour];
        // The sign takes the place of the spaces after the name.
        let line = panel.lines[1];
        let letters = sentence.index_of("%s") + name.len();
        panel.colour.x = settings.line.x + settings.line.advance * letters * line.width / line.columns;
    }
}

// Turns the gears and makes the arrows blink.
fn list_draw(screen) {
    let settings = screen.values.list;
    this.list.tick += 1;
    if !this.list.background.is_empty() {
        for gear in settings.gears {
            this.list.background[gear].turn_z = settings.gear_turn * this.list.tick;
        }
    }
    let more = this.list.lines.len() - settings.lines[this.list.page];
    let is_shown = this.list.entries.len() >= settings.arrows.least + more
        && this.menus.is_empty()
        && this.list.tick % settings.arrows.ticks < settings.arrows.shown;
    for arrow in this.list.arrows {
        arrow.visible = is_shown;
    }
}

// Moves the bar, page by page with left and right.
fn list_move(screen, sounds) {
    let list = this.list;
    let count = list.entries.len();
    let lines = list.lines.len();
    let chosen = if count > 0 { min(list.chosen, count - 1) } else { list.chosen };
    let first = if count >= lines { min(list.first, count - lines) } else { list.first };
    let moved = list_moved(list_way(screen), first, chosen, count, lines);
    if moved.first != list.first || moved.chosen != list.chosen {
        this.list.first = moved.first;
        this.list.chosen = moved.chosen;
        this.list_show(screen);
        screen.sound(sounds.move);
    }
}

// The player reads the list.
fn list_choose(screen, values) {
    let sounds = values.sounds;
    this.list_move(screen, sounds);
    let thing = this.list_chosen();
    let is_roster = this.page == "roster";
    if is_roster && screen.pressed("cancel") {
        this.garage_go(screen, "main");
        screen.sound(sounds.cancel);
    } else if !is_roster && screen.pressed("start") {
        this.garage_ask_leave(screen);
    } else if !is_roster && (screen.pressed("previous") || screen.pressed("next")) {
        let pages = ["main", "warehouse", "crystals"];
        let step = if screen.pressed("previous") { pages.len() - 1 } else { 1 };
        this.garage_go(screen, pages[(pages.index_of(this.page) + step) % pages.len()]);
        screen.sound(sounds.accept);
    } else if screen.pressed("extra") {
        if thing == () {
            screen.sound(sounds.refuse);
        } else {
            this.garage_show_sheet(screen, thing.number);
        }
    } else if screen.pressed("other") {
        this.garage_open_menu(screen, if this.page == "crystals" { "sort_crystals" } else { "sort" });
    } else if screen.pressed("detail") {
        let first = values.list.first_info[this.page];
        this.list.info = if this.list.info == first { "kind" } else { first };
        this.list_show(screen);
        screen.sound(sounds.accept);
    } else if screen.pressed("confirm") && thing != () {
        this.list_pick(screen, values, thing.number);
    }
}

// Picks the thing under the bar: the hand takes a borg at hand, and a menu opens for the others.
fn list_pick(screen, values, number) {
    if this.page == "roster" {
        if this.garage_is_in_force(number) {
            return;
        }
        this.garage_look_at(number);
        this.carried = number;
        this.hand_go_to(screen, this.garage_unit(number).place);
        this.garage_go(screen, "main");
        screen.sound(values.sounds.accept);
    } else {
        this.list_look_at(number);
        this.garage_open_menu(screen, if this.page == "crystals" { "crystal" } else { "stored" });
        this.list_show(screen);
    }
}

// Marks the thing that has a number as known.
fn list_look_at(number) {
    let kind = switch this.page { "roster" => "owned", "warehouse" => "stored", _ => "crystals" };
    let index = this.kept[kind].index_of(|thing| thing.number == number);
    this.kept[kind][index].is_new = false;
}
