// The names of the players of the versus, which they write with a grid of letters.
// In these functions, `this` is the whole screen.

// The rows of letters of each page, in the language of the player.
fn versus_letters(screen, rows) {
    let pages = [];
    for (row, position) in screen.definitions("tables").versus_letters.rows {
        if position % rows == 0 {
            pages.push([]);
        }
        pages[position / rows].push(screen.translate(row.text));
    }
    pages
}

fn name_choose(screen, values, player) {
    let page = values.forces.names;
    let sounds = values.sounds;
    let port = this.ports[player];
    if port.pressed("other") {
        this.name_recall(screen, sounds, player);
    } else if port.pressed("extra") && this.letters.len() > 1 {
        this.letters_turn(page, player);
        screen.sound(sounds.move);
    }
    this.letters_move(screen, sounds, player);
    let name = this.choices[player].name;
    if port.pressed("cancel") {
        if name != "" {
            this.choices[player].name = name.sub_string(0, name.len() - 1);
            screen.sound(sounds.cancel);
        }
    } else if port.pressed("confirm") {
        // The last letter is replaced when there is no room left.
        let place = min(name.len(), this.most_letters - 1);
        this.choices[player].name = name.sub_string(0, place) + this.chosen_letter(player);
        screen.sound(sounds.accept);
    } else if port.pressed("start") {
        if name == "" {
            screen.sound(sounds.refuse);
        } else {
            this.choices[player].doing_accepts("name");
            this.choices[player].waits("leaving", page.leaving);
            this.remember_name(name, values.most_names);
            screen.sound(sounds.accept);
        }
    }
}

// Takes the next of the last names.
fn name_recall(screen, sounds, player) {
    let names = this.setup.names;
    if names.is_empty() {
        screen.sound(sounds.refuse);
        return;
    }
    let recent = this.choices[player].recent;
    this.choices[player].name = names[recent];
    this.choices[player].recent = (recent + 1) % names.len();
    screen.sound(sounds.accept);
}

// Goes to the next page of letters, on the column that matches when there is one.
fn letters_turn(page, player) {
    let letters = this.choices[player].letters;
    letters.page = (letters.page + 1) % this.letters.len();
    let column = 0;
    for one in page.matches {
        if one.page == letters.page && letters.column >= one.first && letters.column <= one.last {
            column = letters.column + one.adds;
        }
    }
    letters.column = column;
    this.choices[player].letters = letters;
}

// Moves among the letters. The rows stop at the first one and at the last one, and avoid the places without a letter.
fn letters_move(screen, sounds, player) {
    let port = this.ports[player];
    let before = this.choices[player].letters;
    let letters = before;
    let columns = this.letters[letters.page][0].len();
    letters.column = (letters.column + repeated_step(port, "left", "right", this.repeat) + columns) % columns;
    if port.pressed("up") {
        letters.row = max(letters.row - 1, 0);
        this.choices[player].letters = letters;
        if this.chosen_letter(player) == screen.definitions("tables").versus_panel.grid.filler {
            letters.row = screen.values.forces.names.first_row;
        }
    } else if port.pressed("down") {
        letters.row = min(letters.row + 1, this.letters[letters.page].len() - 1);
    }
    this.choices[player].letters = letters;
    if letters != before {
        screen.sound(sounds.move);
    }
}

fn chosen_letter(player) {
    let letters = this.choices[player].letters;
    this.letters[letters.page][letters.row].sub_string(letters.column, 1)
}
