// The texts of a sheet and its title, on the flat layer over everything else.

// The texts of each page and their places, which stay hidden. `hold` tells the sides of the picture the pages go with.
fn new_sheet_texts(screen, layer, thing, facts, hold) {
    let pages = sheet_pages_written(screen, layer, thing, facts, hold);
    for name in pages.keys() {
        let lines = [];
        for (text, row) in pages[name] {
            lines.push(#{ text: text, row: row, place: [text.x, text.y], size: text.size, advance: text.advance });
        }
        pages[name] = lines;
    }
    pages
}

// Puts a line, which `this` is, where its page is.
fn line_place(settings, name, at) {
    let text = this.text;
    // The places of the texts are counted from the upper left corner, and those of the pages from the middle.
    let half = [settings.letters[0] / 2.0, settings.letters[1] / 2.0];
    let unit = [settings.sight[0] / settings.letters[0], settings.sight[1] / settings.letters[1]];
    let place = boards_place(settings, name, at, [this.place[0] - half[0], this.place[1] + half[1]], this.row, unit);
    text.x = place[0] + half[0];
    text.y = place[1] - half[1];
    text.size = this.size * at.size;
    text.advance = this.advance * at.size;
}

fn sheet_pages_written(screen, layer, thing, facts, hold) {
    let settings = screen.values.texts;
    let names = layer.held(settings.name.hold);
    let layer = layer.held(hold);
    let pages = #{};
    if facts.is_crystal {
        add_crystal_label(screen, names, thing);
        pages.crystal = sheet_crystal_lines(screen, layer, settings.crystal_lines, thing);
        return pages;
    }
    sheet_add_name(screen, names, settings, thing);
    let borg = screen.definitions("borgs")[thing.borg];
    let own = borg.sheet;
    let number = if "like" in own { texts_number(screen, thing.borg) } else { facts.number };
    let group = number - 1;
    pages.story = [];
    if "story" in own || layer.has_text("borgs", 0, group) {
        let story = if "story" in own { layer.write("borgs", screen.translate(own.story)) } else { layer.text("borgs", 0, group) };
        sheet_set_text(story, settings.story, settings.story.place[0], settings.story.place[1]);
        if "story" in own {
            sheet_fit_text(story, settings.story.widest);
        }
        pages.story.push(story);
    }
    let tables = screen.definitions("tables");
    let kinds = screen.definitions("affinities").ids;
    let lines = [tables.affinity_names.rows[kinds.index_of(borg.affinity)], tables.borg_styles.rows[borg.sheet.style]];
    if facts.jump >= 0 {
        lines.push(tables.borg_jumps.rows[facts.jump]);
    }
    pages.strengths = sheet_lines(layer, settings.lines, lines.map(|line| screen.translate(line.text)));
    pages.attacks = [];
    for (attack, index) in facts.attacks {
        let has_name = "attack_names" in own && attack.slot < own.attack_names.len();
        let number = attack.slot + settings.attacks_per_borg * group;
        if !has_name && !layer.has_text("borgs", 1, number) {
            continue;
        }
        let text = if has_name {
            layer.write("borgs", screen.translate(own.attack_names[attack.slot]))
        } else {
            layer.text("borgs", 1, number)
        };
        sheet_set_text(text, settings.attack, settings.attack.place[0], settings.attack.place[1] + settings.attack.step * index);
        if has_name {
            sheet_fit_text(text, settings.attack.widest);
        }
        pages.attacks.push(text);
    }
    pages
}

// The number of a borg in the collection. A form of a borg has the one of that borg, and a borg that is in no list has 0.
fn sheet_number(screen, borg) {
    let numbers = screen.definitions("tables").borg_list;
    let own = screen.definitions("borgs")[borg];
    if !(borg in numbers) && "form_of" in own {
        borg = own.form_of;
    }
    if borg in numbers { numbers[borg] } else { 0 }
}

// The number in the texts of the disc of a borg, or of the one it is like, and so on.
fn texts_number(screen, borg) {
    let borgs = screen.definitions("borgs");
    // Borgs that are like each other lead to the last one that is seen.
    for step in 0..borgs.ids.len() {
        let sheet = borgs[borg].sheet;
        if !("like" in sheet) {
            break;
        }
        borg = sheet.like;
    }
    sheet_number(screen, borg)
}

// The picture of the name of the borg.
fn sheet_add_name(screen, layer, settings, thing) {
    let definition = screen.definitions("borgs")[thing.borg];
    if !("name_pictures" in definition) {
        let name = layer.letter(settings.name.lettering, screen.translate(definition.name).to_upper());
        name.x = settings.name.place[0];
        name.y = -settings.name.place[1] - settings.name.size[1] / 2.0;
        return;
    }
    let pictures = definition.name_pictures;
    if !("sheet" in pictures) {
        return;
    }
    let area = [0, 0] + settings.name.size;
    let name = layer.picture(#{ scene: pictures.sheet, piece: 0 }, area);
    name.x = settings.name.place[0];
    name.y = -settings.name.place[1];
}

// What some parts of a borg make: how many parts, then the name of the borg.
fn sheet_crystal_lines(screen, layer, settings, thing) {
    let tables = screen.definitions("tables");
    let needed = if thing.borg in tables.borg_recipes { tables.borg_recipes[thing.borg].parts } else { 0 };
    let count = screen.translate(tables.crystal_letters.rows[screen.values.texts.first_digit + needed].text);
    let name = screen.translate(screen.definitions("borgs")[thing.borg].name);
    let parts = [count, name];
    let written = [];
    for row in tables.crystal_page.rows {
        let line = screen.translate(row.text);
        if line.is_empty() {
            continue;
        }
        written.push(if "%s" in line && !parts.is_empty() { filled(line, parts.shift()) } else { line });
    }
    if !parts.is_empty() {
        written.insert(settings.name_line, name);
    }
    sheet_lines(layer, settings, written)
}

// Lines of text around the same place.
fn sheet_lines(layer, settings, written) {
    let lines = [];
    for (line, index) in written {
        let text = layer.write("borgs", line);
        sheet_set_text(text, settings, 0.0, settings.tops[index]);
        text.x = settings.middle - text.width * settings.advance / 2.0;
        lines.push(text);
    }
    lines
}

// Makes the letters of a mod smaller when they are too wide for their place, as those of a Japanese disc are.
fn sheet_fit_text(text, widest) {
    let width = text.width * text.advance;
    if width > widest {
        text.size *= widest / width;
        text.advance *= widest / width;
    }
}

fn sheet_set_text(text, settings, x, y) {
    text.size = settings.size;
    text.advance = settings.advance;
    text.colour = settings.colour;
    text.x = x;
    text.y = -y;
}
