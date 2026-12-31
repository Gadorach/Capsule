// What every screen of the modes is made of: the background of the challenge, the hints of the buttons, and texts of
// several lines.
// In the functions that change them, `this` is one of them.

fn new_mode_board(screen, settings) {
    let challenge = screen.definitions("screens").challenge.values.hints;
    let rows = screen.definitions("tables").challenge_hints.rows;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.has_haze = false;
    layer.sorted = true;
    screen.background(0.0, 0.0, 0.0);
    let back = layer.fitted("covering").actor(settings.scene, settings.back.piece);
    back.play(0);
    back.speed = 0.0;
    back.look = settings.back.look;
    let words = settings.get("words") ?? [];
    let hints = [];
    for (row, index) in settings.hints.rows {
        let hint = rows[row];
        if words.some(|word| word.hint == index) {
            hint.pieces[settings.hint_word] = -1;
        }
        hint.place = [settings.hints.places[index], challenge.place[0], challenge.place[1]];
        hint.pages = 1;
        hints.push(new_menu_hint(layer, settings.scene, hint, challenge + #{ pages: ["mode"], boards: #{} }));
    }
    let written = [];
    for word in words {
        let letter = hints[word.hint].layer.letter(word.style, screen.translate(word.text));
        letter.size = word.size;
        written.push(#{ letter: letter, hint: word.hint, offset: word.offset });
    }
    #{
        layer: layer,
        back: back,
        words: written,
        ticks: settings.back.ticks,
        hints: hints,
        look: challenge + #{ pages: ["mode"], boards: #{} },
        tick: 0,
    }
}

// Moves the background and the hints, which go away once the player has chosen.
fn board_draw(is_active) {
    this.tick += 1;
    this.back.frame = this.tick % this.ticks;
    let is_second = this.tick / this.look.ticks % 2 == 1;
    for index in 0..this.hints.len() {
        this.hints[index].hint_draw(#{ mode: is_active }, this.look, is_second);
    }
    for word in this.words {
        let button = this.hints[word.hint].actors[0];
        word.letter.place(button.x + word.offset[0], button.y + word.offset[1], button.z + word.offset[2]);
    }
}

// Words in the middle of a place, made smaller when they would be wider than it.
fn put_words(layer, words, settings) {
    let written = words.to_upper();
    let letter = layer.letter(settings.style, written);
    letter.place(settings.place[0], settings.place[1], settings.place[2]);
    letter.size = min(settings.size, settings.most / layer.letter_width(settings.style, written));
    letter
}

// Lines of text, one under the other, that go from a place to the right.
fn new_mode_lines(layer, settings, place) {
    let lines = [];
    for index in 0..settings.lines {
        let line = layer.write("messages", "");
        line.stance = "upright";
        line.size = settings.size;
        line.advance = settings.advance;
        line.colour = settings.colour;
        line.x = place[0];
        line.y = place[1] + settings.line * index;
        line.z = place[2];
        lines.push(line);
    }
    #{ lines: lines }
}

fn lines_write(text) {
    let written = text.split("\n");
    for index in 0..this.lines.len() {
        this.lines[index].write(if index < written.len() { written[index] } else { "" });
    }
}
