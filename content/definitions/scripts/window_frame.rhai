// What is around the pages of a menu on the whole window: the backdrop, the names of the pages, and what the buttons do.
// In these functions, `this` is the board.

// The backdrop, which lets what is behind the menu be seen on some pages.
fn frame_back(half) {
    this.behind = [];
    if this.look.clear_pages.contains(this.page) {
        return;
    }
    let look = this.look;
    let whole = [half[0] * 2.0, half[1] * 2.0];
    this.behind.push(this.sheets.back.sheet_box([0.0, 0.0], whole, "back", look.panel.round));
    let shade = this.sheets.back.layer.shade(0, 255);
    shade.place(-half[0], half[1], this.sheets.back.sheet_depth());
    shade.width = whole[0];
    shade.height = whole[1];
    let deep = look.colours.deep;
    shade.paint(deep[0], deep[1], deep[2]);
    this.behind.push(shade);
    for piece in look.backdrop {
        let place = [piece.corner[0] * half[0] + piece.place[0], piece.corner[1] * half[1] + piece.place[1]];
        this.behind += this.frame_turns("back", piece, place, "gear");
    }
}

// Draws on a sheet something that keeps turning, and gives all of it.
fn frame_turns(sheet, piece, place, colour) {
    let actor = this.sheets[sheet].sheet_shape(this.look.shapes[piece.shape], place, piece.size, colour);
    actor.turn_x = piece.lean[0];
    actor.turn_y = piece.lean[1];
    actor.turn_z = piece.lean[2];
    this.board_turns(actor, piece.turn);
    if !("rim" in piece) {
        return [actor];
    }
    [actor, this.sheets[sheet].sheet_shape(this.look.shapes[piece.rim], place, piece.size, colour)]
}

// The name of the screen and those of the pages. Gives how high the room under them goes.
fn frame_head(half) {
    let look = this.look;
    let header = look.header;
    let tabs = header.tab;
    let widths = [];
    let whole = -tabs.gap;
    for page in this.pages {
        let width = this.sheets.head.sheet_width(this.words[page], tabs) + tabs.room;
        widths.push(width);
        whole += width + tabs.gap;
    }
    let title = this.words.title;
    let left = -half[0] + header.margin;
    let side = left + header.title.side + this.sheets.head.sheet_width(title, header.title) + header.margin;
    let is_beside = side + whole + header.margin <= half[0];
    let height = if is_beside { header.height } else { header.height + header.row };
    this.sheets.head.sheet_box([0.0, half[1] - height / 2.0 + header.height], [half[0] * 2.0 + header.height, height + header.height * 2.0], "rule", 0.1);
    this.sheets.head.sheet_box([0.0, half[1] - height], [half[0] * 2.0 + header.height, look.panel.edge], "edge");

    let middle = half[1] - header.height / 2.0;
    this.frame_turns("head", header.emblem, [left + header.emblem.size, middle], "orange");
    this.sheets.head.sheet_words(title, [left + header.title.side, middle], header.title, header.title.colour, half[0]);
    if this.aside != "" {
        // They have the end of the room that the tabs leave.
        let end = half[0] - header.margin - if is_beside && whole > 0.0 { whole + header.margin } else { 0.0 };
        this.sheets.head.sheet_words_to(this.aside, [end, middle], header.aside, header.aside.colour, end - side);
    }

    let share = 1.0;
    let across = half[0] - header.margin - whole;
    if !is_beside {
        middle -= header.row;
        share = min(1.0, (half[0] - header.margin) * 2.0 / whole);
        across = -whole * share / 2.0;
    }
    for (page, place) in this.pages {
        let size = [widths[place] * share, tabs.height];
        let at = [across + size[0] / 2.0, middle];
        let is_shown = page == this.page;
        this.sheets.head.sheet_box(at, size_grown(size, 1.5), if is_shown { "bronze" } else { "faint" });
        this.sheets.head.sheet_box(at, size, if is_shown { "sun" } else { "well" });
        this.sheets.head.sheet_words(this.words[page], at, tabs, if is_shown { "ink" } else { "light" }, size[0] - tabs.room * share / 2.0);
        this.board_zone("page", place, at, size_grown(size, tabs.gap / 2.0));
        across += size[0] + tabs.gap * share;
    }
    half[1] - height
}

// The keys that do something here, and what they do. Gives how low the room over them goes.
fn frame_foot(half) {
    let look = this.look;
    let footer = look.footer;
    let middle = -half[1] + footer.height / 2.0;
    this.sheets.foot.sheet_box([0.0, middle - footer.height], [half[0] * 2.0 + footer.height, footer.height * 3.0], "rule", 0.1);
    let across = -half[0] + footer.margin;
    for hint in look.hints {
        if "page" in hint && hint.page != this.page {
            continue;
        }
        let caps = this.frame_keys(hint.buttons);
        if caps.len() == 0 {
            continue;
        }
        for cap in caps {
            let width = max(this.sheets.foot.sheet_width(cap, footer.key) + footer.key.room, footer.key.height);
            let at = [across + width / 2.0, middle];
            this.sheets.foot.sheet_box([at[0], at[1] - 1.5], [width, footer.key.height], "faint", footer.key.round);
            this.sheets.foot.sheet_box(at, [width, footer.key.height], "steel", footer.key.round);
            this.sheets.foot.sheet_words(cap, at, footer.key, footer.key.colour, width);
            across += width + footer.key.gap;
        }
        let word = this.words[hint.word];
        this.sheets.foot.sheet_words(word, [across, middle], footer.word, footer.word.colour, half[0]);
        let width = this.sheets.foot.sheet_width(word, footer.word);
        if hint.word == "back" {
            this.board_zone("back", 0, [across + width / 2.0, middle], [width + footer.gap, footer.height]);
        }
        across += width + footer.gap;
    }
    -half[1] + footer.height
}

// What is written on the first key of some buttons, on what the player holds.
fn frame_keys(buttons) {
    let caps = [];
    if this.computer == () {
        return caps;
    }
    for device in this.computer.devices {
        if !device.is_used {
            continue;
        }
        for button in buttons {
            for control in device.controls {
                if control.moment == "screens" && control.id == button && control.keys.len() > 0 {
                    caps.push(control.keys[0].to_upper());
                }
            }
        }
    }
    caps
}
