// The pages of the online menus that are made of lines: buttons, lists, what the player writes, and one player or two.
// In these functions, `this` is the board.

// What happens, over the hints. Gives how low the page goes, which leaves room for one line even when there is none.
fn told_draw(bottom, most) {
    let look = this.look.told;
    let count = this.told.len();
    let high = max(count, 1) * look.step + look.inside * 2.0;
    let middle = bottom + look.margin + high / 2.0;
    if count > 0 {
        let wide = 0.0;
        for words in this.told {
            wide = max(wide, this.sheets.foot.sheet_width(words, look));
        }
        let size = [min(wide + look.room, most - look.room), high];
        let round = (look.step + look.inside * 2.0) / 2.0;
        this.sheets.foot.sheet_box([0.0, middle], size_grown(size, look.edge), "edge", round + look.edge);
        this.sheets.foot.sheet_box([0.0, middle], size, "paper", round);
        for (words, place) in this.told {
            let height = middle + ((count - 1) / 2.0 - place) * look.step;
            this.sheets.foot.sheet_words(words, [0.0, height], look, "ink", size[0] - look.room / 2.0);
        }
    }
    middle + high / 2.0
}

// The panel of a page that has some room for its lines, under what is written over them. Gives how high the lines go.
fn page_panel(top, bottom, wide, high) {
    let inside = this.look.panel.inside;
    let head = if this.heading == "" { 0.0 } else { this.look.heading.height };
    let size = [wide, high + head + inside * 2.0];
    let middle = (top + bottom) / 2.0;
    this.sheets.page.sheet_panel([0.0, middle], size);
    let highest = middle + size[1] / 2.0 - inside;
    this.heading_draw(highest - head / 2.0, wide - this.look.menu.margin);
    highest - head
}

fn heading_draw(height, most) {
    let look = this.look.heading;
    let wide = min(this.sheets.page.sheet_width(this.heading, look), most);
    this.sheets.page.sheet_words(this.heading, [-wide / 2.0, height], look, look.colour, most);
}

fn menu_draw(top, bottom) {
    let look = this.look.menu;
    let count = this.lines.len();
    let highest = this.page_panel(top, bottom, look.width, count * look.step);
    for place in 0..count {
        this.button_draw(place, [0.0, highest - (place + 0.5) * look.step], [look.width - look.margin * 2.0, this.look.line.button.height]);
    }
}

// A line that is a button, which cannot be reached while it is closed, and does nothing while it waits for something.
fn button_draw(place, at, size) {
    let line = this.lines[place];
    let is_ready = line.is_open && !line_waits(line);
    if is_ready {
        this.sheets.page.sheet_button(at, size, line.words, place == this.line);
    } else {
        if line.is_open && place == this.line {
            this.sheets.page.sheet_box(at, size_grown(size, this.look.line.button.outline), "light");
        }
        this.sheets.page.sheet_box(at, size, "faint");
        this.sheets.page.sheet_words(line.words, at, this.look.line.choice, "dim", size[0] - size[1]);
    }
    if line.is_open {
        this.board_zone("button", place, at, size);
    }
}

fn line_waits(line) {
    line.get("waits") ?? false
}

fn list_draw(top, bottom) {
    let look = this.look.list;
    let panel = this.look.panel;
    let count = this.lines.len();
    let step = if this.lines.some(|line| "who" in line) { look.card.step } else { look.step };
    let head = if this.heading == "" { 0.0 } else { this.look.heading.height };
    let room = top - bottom - panel.margin - panel.inside * 2.0 - head;
    this.rows = max(1, min(count, (room / step).floor().to_int()));
    this.first = max(0, min(max(min(this.first, this.line), this.line - this.rows + 1), count - this.rows));
    let highest = this.page_panel(top, bottom, look.width, this.rows * step);
    if count == 0 {
        this.bar_height = ();
        this.sheets.page.sheet_words(this.facts.get("empty") ?? this.words.none, [0.0, highest - step / 2.0], this.look.line.choice, "dim", look.width);
        return;
    }
    let is_long = count > this.rows;
    let rail = if is_long { panel.rail } else { 0.0 };
    let chosen = highest - (this.line - this.first + 0.5) * step;
    if this.lines[this.line].is_open && !this.is_button(this.line) {
        this.rows_bar([look.width - this.look.bar.margin * 2.0 - rail, step - this.look.bar.gap], -rail / 2.0, chosen);
    } else {
        this.bar_height = ();
    }
    for place in this.first..(this.first + this.rows) {
        let height = highest - (place - this.first + 0.5) * step;
        this.list_line(place, height, step, look.width / 2.0 - look.end - rail);
    }
    if is_long {
        let whole = this.rows * step;
        this.rows_rail([look.width / 2.0 - panel.rail, highest - whole / 2.0], whole - step / 2.0);
    }
}

// What sends the letters of a form is a button.
fn is_button(place) {
    this.kind == "form" && !this.lines[place].is_written
}

fn list_line(place, height, step, right) {
    let look = this.look.list;
    let line = this.lines[place];
    let left = look.side - look.width / 2.0;
    if this.is_button(place) {
        let button = this.look.line.button;
        this.button_draw(place, [0.0, height], [button.width, button.height]);
        return;
    }
    this.board_zone("button", place, [0.0, height], [look.width, step]);
    if "who" in line {
        let card = look.card;
        this.card_draw([left + card.size[0] / 2.0, height], card.size, line.who, false);
        for (fact, index) in line.facts {
            let at = height + ((line.facts.len() - 1) / 2.0 - index) * card.apart * 2.0;
            this.sheets.page.sheet_words_to(fact.words, [right, at], card.fact, fact.colour, card.room);
        }
        return;
    }
    if line.is_written {
        this.field_draw(line, [right - look.field.width / 2.0, height], [look.field.width, look.field.height], place == this.line);
        this.sheets.page.sheet_words(line.words, [left, height], look.word, "light", right - look.field.width - left);
        return;
    }
    let tone = this.look.tones[line.tone];
    let beside = this.sheets.page.sheet_width(line.note, look.note);
    this.sheets.page.sheet_words_to(line.note, [right, height], look.note, tone, right - left);
    this.sheets.page.sheet_words(line.words, [left, height], look.word, if line.tone == "calls" { tone } else { "light" }, right - left - beside - look.end);
}

// What the player writes, whose end is always seen.
fn field_draw(line, place, size, is_chosen) {
    let look = this.look.list.field;
    if is_chosen {
        this.sheets.page.sheet_box(place, size_grown(size, 1.5), "sun");
    }
    this.sheets.page.sheet_box(place, size, "well");
    let left = place[0] - size[0] / 2.0 + look.side;
    let most = size[0] - look.side * 2.0;
    let wide = this.sheets.page.sheet_width(line.note, look);
    this.sheets.page.sheet_words(line.note, [left, place[1]], look, "light", most);
    if is_chosen {
        this.caret_draw([left + min(wide, most) + this.look.caret.size[0] * 2.0, place[1]]);
    }
}

fn caret_draw(place) {
    this.caret = this.sheets.page.sheet_box(place, this.look.caret.size, "sun", 0.5);
    this.beat = 0;
}

// Lines of which each one has several choices, under the card of the player when there is one.
fn choices_draw(top, bottom) {
    if "who" in this.facts {
        let size = this.look.card.alone;
        let margin = this.look.panel.margin;
        this.card_draw([0.0, top - margin - size[1] / 2.0], size, this.facts.who, false);
        top -= margin + size[1];
    }
    this.rows_draw(top, bottom);
}

// One player, and what can be done with them.
fn person_draw(top, bottom) {
    let look = this.look.menu;
    let size = this.look.card.alone;
    let margin = this.look.panel.margin;
    let count = this.lines.len();
    let high = size[1] + margin * 2.0 + count * look.step;
    let highest = (top + bottom + high) / 2.0;
    this.card_draw([0.0, highest - size[1] / 2.0], size, this.facts.who, false);
    highest -= size[1] + margin;
    for place in 0..count {
        this.button_draw(place, [0.0, highest - (place + 0.5) * look.step], [look.width - look.margin * 2.0, this.look.line.button.height]);
    }
}

// The player, alone or in front of another one, with what is about to happen or what has.
fn facing_draw(half, top, bottom) {
    let look = this.look.card;
    let menu = this.look.menu;
    let people = this.facts.people;
    let count = this.lines.len();
    let is_narrow = half[0] * 2.0 < look.facing[0] * 2.0 + look.apart * 2.0;
    let middle = (top + bottom) / 2.0 + count * menu.step / 2.0;
    let size = if people.len() == 1 { look.alone } else { look.facing };
    let heading = this.look.heading;
    this.heading_draw(middle + size[1] / 2.0 * if is_narrow { 2.0 } else { 1.0 } + look.apart, half[0] * 2.0 - heading.height);
    for (who, index) in people {
        let side = if people.len() == 1 { 0.0 } else { index * 2.0 - 1.0 };
        let place = if is_narrow {
            [0.0, middle - side * (size[1] + look.apart) / 2.0]
        } else {
            [side * (size[0] + look.apart) / 2.0, middle]
        };
        this.card_draw(place, size, who, false);
    }
    if people.len() > 1 {
        let wide = this.sheets.page.sheet_width(this.words.versus_sign, heading);
        this.sheets.page.sheet_words(this.words.versus_sign, [-wide / 2.0, middle], heading, heading.colour, look.apart);
    }
    let highest = middle - size[1] / 2.0 * if is_narrow { 2.0 } else { 1.0 } - look.apart / 2.0;
    for place in 0..count {
        this.button_draw(place, [0.0, highest - (place + 0.5) * menu.step], [menu.width - menu.margin * 2.0, this.look.line.button.height]);
    }
}
