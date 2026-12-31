// The player writes a name with the letters of a grid.
// In the functions that change it, `this` is the entry.

// The entry of a kind of name.
fn new_name_entry(screen, kind) {
    let settings = screen.definitions("tables").name_entry;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.has_haze = false;
    layer.visible = false;
    #{
        settings: settings,
        kind: settings.kinds[kind],
        layer: layer,
        state: "away",
        tick: 0,
        parts: [],
        // Number of the page of letters, and the words of each page.
        page: 0,
        pages: [],
        column: 0,
        row: 0,
        letters: [],
        caret: 0,
        // Ticks since the caret last appeared, since the entry is there, and since the name is accepted.
        beat: 0,
        count: 0,
        accepted: (),
    }
}

// Shows the grid, for the player to change a name.
fn entry_open(screen, name) {
    let settings = this.settings;
    let pages = screen.definitions("tables")[settings.table].rows;
    this.pages = pages.map(|page| screen.translate(page.text));
    this.page = 0;
    this.column = 0;
    this.row = 0;
    this.letters = name.to_chars();
    this.caret = this.letters.len();
    this.beat = 0;
    this.count = 0;
    this.accepted = ();
    for part in settings.parts {
        this.entry_put(part);
    }
    this.entry_put(#{ piece: this.kind.title, place: settings.title_place });
    this.stars = [];
    for star in settings.stars.places {
        let actor = this.entry_put(#{ piece: settings.stars.piece, place: star });
        actor.turn_z = screen.random(settings.whole_turn);
        this.stars.push(actor);
    }
    for (parts, page) in settings.pages {
        for part in parts {
            this.entry_put(part);
            this.parts[this.parts.len() - 1].page = page;
        }
    }
    for (pair, side) in settings.hints {
        for (piece, phase) in pair.pieces {
            this.entry_put(#{ piece: piece, place: pair.place });
            this.parts[this.parts.len() - 1].phase = phase;
        }
    }
    this.caption = this.entry_put_caption(screen);
    this.caption.visible = false;
    this.prompt = this.entry_put(#{ piece: this.kind.prompt, place: settings.prompt.place });
    this.cursor = this.entry_put(settings.cursor);
    this.texts = [];
    this.layer.visible = true;
    this.slide_start("arriving");
}

fn entry_put(part) {
    let actor = put(this.layer, this.settings.scene, part.piece, part.place);
    this.parts.push(#{ actor: actor, y: part.place[1] });
    actor
}

// What tells what is written: a piece of the scene, or the words of a kind that has its own.
fn entry_put_caption(screen) {
    let place = this.settings.caption.place;
    if !("caption" in this.kind) {
        return this.entry_put(this.settings.caption);
    }
    let caption = this.kind.caption;
    let words = this.layer.letter(caption.style, screen.translate(caption.words));
    words.place(place[0], place[1], place[2]);
    this.parts.push(#{ actor: words, y: place[1] });
    words
}

// The name once it is written and the grid is away, or nothing.
fn entry_update(screen, sounds) {
    let settings = this.settings;
    let share = this.slide_step(settings.ticks);
    if share == () {
        this.layer.clear();
        this.layer.visible = false;
        this.parts = [];
        return this.entry_name();
    }
    this.entry_draw(settings, share);
    if this.state != "there" {
        return;
    }
    this.count += 1;
    this.caption.visible = true;
    size_caption(this.caption, settings.caption, this.count);
    if "caption" in this.kind {
        this.caption.width *= this.kind.caption.size;
        this.caption.height *= this.kind.caption.size;
    }
    if this.accepted == () {
        this.beat = (this.beat + 1) % (settings.caret.ticks + 1);
        this.entry_choose(screen, sounds);
    } else {
        this.entry_leave(settings.prompt);
    }
    if this.state == "there" {
        this.entry_write(settings);
    }
}

fn entry_name() {
    let name = "";
    for letter in this.letters {
        name += letter;
    }
    name
}

fn entry_draw(settings, share) {
    let shift = settings.far * share;
    for part in this.parts {
        part.actor.y = part.y + shift;
        if "page" in part {
            part.actor.visible = part.page == this.page;
        }
        if "phase" in part {
            part.actor.visible = this.count / settings.hint_ticks % 2 == part.phase;
        }
    }
    for star in this.stars {
        star.turn_z += settings.turn;
    }
    this.cursor.turn_z += settings.turn;
    this.cursor.x = settings.cursor.columns[this.column];
    this.cursor.y = settings.cursor.rows[this.row] + shift;
    this.prompt.look = (this.count % settings.prompt.cycle) / settings.prompt.step;
    let shown = switch this.state {
        "arriving" => this.tick,
        "leaving" => settings.ticks - this.tick,
        _ => settings.ticks,
    };
    this.layer.shade([0.0, 0.0, 0.0], settings.shade * shown / settings.ticks);
}

// Writes, erases, moves in the name or in the grid, or accepts the name.
fn entry_choose(screen, sounds) {
    let settings = this.settings;
    let count = this.letters.len();
    let is_full = count >= this.kind.most_letters;
    if screen.pressed("start") {
        if count == 0 {
            screen.sound(sounds.refuse);
        } else {
            this.accepted = 0;
            screen.sound(sounds.accept);
        }
    } else if screen.pressed("confirm") {
        if !is_full {
            this.letters.insert(this.caret, this.entry_letter());
            this.caret += 1;
            this.beat = 0;
            screen.sound(sounds.accept);
        }
    } else if screen.pressed("cancel") {
        if this.caret > 0 {
            this.caret -= 1;
            this.letters.remove(this.caret);
            this.beat = 0;
            screen.sound(sounds.cancel);
        } else if count == 0 && this.kind.get("can_leave") ?? false {
            screen.sound(sounds.cancel);
            this.entry_erase();
            this.slide_start("leaving");
        }
    } else if screen.pressed("extra") {
        this.entry_turn_page(screen, sounds);
    } else if screen.repeated("previous") {
        if !is_full && this.caret > 0 {
            this.entry_move(screen, sounds, #{ caret: this.caret - 1 });
        }
    } else if screen.repeated("next") {
        if !is_full && this.caret < count {
            this.entry_move(screen, sounds, #{ caret: this.caret + 1 });
        }
    } else {
        let columns = settings.cursor.columns.len();
        let rows = settings.cursor.rows.len();
        if screen.repeated("right") {
            this.entry_move(screen, sounds, #{ column: (this.column + 1) % columns });
        } else if screen.repeated("left") {
            this.entry_move(screen, sounds, #{ column: (this.column + columns - 1) % columns });
        } else if screen.repeated("down") {
            this.entry_move(screen, sounds, #{ row: (this.row + 1) % rows });
        } else if screen.repeated("up") {
            this.entry_move(screen, sounds, #{ row: (this.row + rows - 1) % rows });
        }
    }
}

fn entry_move(screen, sounds, change) {
    this.mixin(change);
    this.beat = 0;
    screen.sound(sounds.move);
}

// Goes to the next page, unless every page has the same letters in the language of the player.
fn entry_turn_page(screen, sounds) {
    let next = (this.page + 1) % this.pages.len();
    if this.pages[next] != this.pages[this.page] {
        this.page = next;
        screen.sound(sounds.move);
    }
}

// The letter under the cursor.
fn entry_letter() {
    let position = this.row * this.settings.cursor.columns.len() + this.column;
    this.pages[this.page].sub_string(position, 1)
}

// The prompt blinks, then fades before the grid goes away.
fn entry_leave(prompt) {
    this.accepted += 1;
    if this.accepted <= prompt.blink_ticks {
        this.prompt.visible = this.accepted / prompt.blink % 2 == 0;
        return;
    }
    this.prompt.visible = true;
    let left = prompt.blink_ticks + prompt.fade - this.accepted;
    this.prompt.opacity = max(left, 0).to_float() / prompt.fade;
    if left <= 0 {
        this.entry_erase();
        this.slide_start("leaving");
    }
}

// Writes the name with its caret, and the letter under the cursor.
fn entry_write(settings) {
    this.entry_erase();
    let letters = settings.letters;
    let x = letters.columns[this.column] + letters.shift[0];
    let y = letters.rows[this.row] + letters.shift[1];
    this.entry_write_at(this.entry_letter(), x, y, letters);
    let name = this.kind.get("name") ?? settings.name;
    let written = this.entry_write_at(this.entry_shown(), this.kind.x, name.y, name);
    if "room" in this.kind {
        fit_name(written, name, this.kind.room);
    }
    let caret = settings.caret;
    if this.letters.len() < this.kind.most_letters && this.beat < caret.shown {
        let text = this.entry_write_at(caret.letter, this.kind.x, name.y, name);
        text.x += this.caret * written.advance * text.width;
    }
}


// The name as it is written, only the last letter of a kind that is `hidden` being told.
fn entry_shown() {
    let name = this.entry_name();
    if !("hidden" in this.kind) || name == "" {
        return name;
    }
    let shown = "";
    shown.pad(name.len() - 1, this.kind.hidden);
    shown + this.letters[this.letters.len() - 1]
}

fn entry_write_at(words, x, y, look) {
    let text = this.layer.write(this.settings.messages, words);
    text.x = x;
    text.y = -y;
    text.size = look.size;
    text.advance = look.advance;
    text.colour = look.colour;
    this.texts.push(text);
    text
}

fn entry_erase() {
    for text in this.texts {
        this.layer.remove(text);
    }
    this.texts = [];
}
