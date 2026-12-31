// The words of the pages of a menu, and what its buttons do.
// In the functions that change them, `this` is one of them.

// The words of a page, which come some ticks after it.
fn new_menu_word(layer, scene, piece, place, delay) {
    #{ actor: put_plain(layer, scene, piece, place), delay: delay, wait: delay, beat: 0, opacity: 1.0 }
}

// They jump when they come, then they beat.
fn word_draw(is_there, beat, fading) {
    if is_there {
        if this.wait > 0 {
            this.wait -= 1;
        } else {
            this.beat += 1;
            this.opacity = min(this.opacity + fading, 1.0);
        }
    } else if this.beat > 0 {
        this.beat += 1;
        this.opacity -= fading;
        if this.opacity <= 0.0 {
            this.beat = 0;
            this.opacity = 1.0;
            this.wait = this.delay;
        }
    }
    if this.beat >= beat.ticks * 2 {
        this.beat -= beat.ticks;
    }
    let size = beat_size(this.beat, beat);
    this.actor.width = size[0];
    this.actor.height = size[1];
    this.actor.opacity = this.opacity;
    this.actor.visible = this.beat > 0;
}

// A hint is made of a letter, a word, a button that has two pictures and a disc, some of them missing.
// It goes with the sides of the picture, unless it is on a board, which stays in the middle.
fn new_menu_hint(layer, scene, hint, settings) {
    let is_on_board = is_among(hint.pages, settings.pages, settings.boards);
    let layer = layer.held(if is_on_board { settings.board_hold } else { settings.hold });
    let parts = [];
    let actors = [];
    let across = [];
    // The nearest part is drawn last.
    for index in range(hint.pieces.len() - 1, -1, -1) {
        if hint.pieces[index] < 0 {
            continue;
        }
        let part = settings.parts[index];
        let actor = put_plain(layer, scene, hint.pieces[index], hint.place);
        actor.width = part.size;
        actor.height = part.size;
        actors.push(actor);
        across.push(part.x);
        if index == settings.blinking {
            parts.push(#{ actor: actor, piece: hint.pieces[index] });
        }
    }
    let made = #{
        pages: hint.pages,
        layer: layer,
        place: hint.place,
        is_on_board: is_on_board,
        actors: actors,
        // How far each part is from the middle of the hint.
        across: across,
        buttons: parts,
        // How far it is from its place, from 0 to 1.
        away: 1.0,
    };
    made.hint_place(settings);
    made
}

// Puts its parts where they go in the picture. It waits under it, which is further down in a high window.
fn hint_place(settings) {
    let spread = this.layer.spread;
    let middle = this.place[0] * if this.is_on_board { 1.0 } else { spread[0] };
    let height = this.place[1];
    let under = (height - settings.far) * spread[1];
    for (actor, index) in this.actors {
        actor.x = middle + this.across[index];
        actor.y = height + (under - height) * this.away;
    }
}

// It comes from below while one of its pages is among those that are `active`.
fn hint_draw(active, settings, is_second) {
    let is_active = is_among(this.pages, settings.pages, active);
    this.away += ((if is_active { 0.0 } else { 1.0 }) - this.away) * settings.share;
    this.hint_place(settings);
    for button in this.buttons {
        button.actor.piece = button.piece + if is_second { 1 } else { 0 };
    }
}

// Whether one of the pages, each of which has a bit, is among those that `are` something.
fn is_among(bits, pages, are) {
    for (page, bit) in pages {
        if (bits & (1 << bit)) != 0 && page in are && are[page] {
            return true;
        }
    }
    false
}

// Whether each page `is_there`, `is_active` or `is_accepted`.
fn pages_that(pages, what) {
    let are = #{};
    for page in pages.keys() {
        are[page] = pages[page][what];
    }
    are
}
