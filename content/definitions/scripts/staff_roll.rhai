// The names of those who made the game, which go up in front of a screen.
// In the functions that change it, `this` is the roll. The first letter of a line tells what it is, and the second one
// how far the next line is.

fn new_staff_roll(screen, layer, scene) {
    let tables = screen.definitions("tables");
    let settings = tables.staff_roll;
    #{
        layer: layer,
        scene: scene,
        settings: settings,
        letters: tables.staff_letters.rows,
        gaps: tables.staff_gaps.rows,
        pictures: tables.staff_pictures.rows,
        lines: (settings.own + settings.rows).map(|row| screen.translate(row.text)),
        screen: layer.actor(scene, settings.screen),
        // The next line, how far the last one has gone, and how far it goes before the next one.
        next: 0,
        way: 0.0,
        gap: 0.0,
        shown: [],
    }
}

// Goes on with the roll, and tells whether something is left to see.
fn roll_update() {
    this.roll_move();
    this.way += this.settings.speed;
    if this.next < this.lines.len() && this.way >= this.gap {
        this.way = 0.0;
        this.roll_next();
    }
    !this.shown.is_empty()
}

// Moves what is shown, but the last picture, which stays in the middle for a moment.
fn roll_move() {
    let settings = this.settings;
    let last = settings.last;
    let is_alone = this.shown.len() == 1;
    let gone = 0;
    for position in 0..this.shown.len() {
        let line = this.shown[position];
        let before = line.height;
        if line.kind != last.kind {
            line.height += settings.speed;
        } else if line.wait == () {
            line.height = min(line.height + settings.speed, last.height);
            if is_alone {
                line.wait = last.ticks;
            }
        } else {
            line.wait -= 1;
        }
        for actor in line.actors {
            actor.y += line.height - before;
        }
        if line.height >= settings.top || line.wait == 0 {
            this.roll_remove(line);
            gone += 1;
        }
        this.shown[position] = line;
    }
    this.shown.drain(0..gone);
}

fn roll_remove(line) {
    for actor in line.actors {
        this.layer.remove(actor);
    }
}

// Shows the next line, unless it is the end.
fn roll_next() {
    let settings = this.settings;
    let line = this.lines[this.next];
    let kind = parse_int(line.sub_string(0, 1));
    this.next += 1;
    if kind == settings.end {
        this.next = this.lines.len();
        return;
    }
    let first = settings.pictures.first;
    let shown = if kind >= first {
        this.roll_picture(kind, this.pictures[kind - first])
    } else {
        this.roll_words(kind, line.sub_string(2))
    };
    this.shown.push(shown);
    this.gap = this.gaps[parse_int(line.sub_string(1, 1))].gap;
}

fn roll_picture(kind, picture) {
    let place = this.settings.pictures.place;
    let height = place[1] - picture.lower;
    let actor = this.roll_put(picture.piece, [place[0], height, place[2]]);
    #{ kind: kind, height: height, actors: [actor], wait: () }
}

// Writes words in the middle of the screen, in the colour of their kind.
fn roll_words(kind, words) {
    let settings = this.settings.words;
    let start = (settings.columns - words.len()) / 2.0;
    let actors = [];
    let low = settings.low_line;
    for (letter, position) in words.to_chars() {
        let is_low = letter.to_string() == low.letter;
        let drawn = if is_low { low.like[0] } else { letter };
        let code = drawn.to_int() - settings.first_code;
        if code > 0 && code < this.letters.len() {
            let along = start + position;
            let place = settings.place;
            let actor = this.roll_put(this.letters[code].piece, [
                place[0] + settings.step[0] * along,
                place[1] - if is_low { low.drop } else { 0.0 },
                place[2] + settings.step[1] * along,
            ]);
            actor.look = kind;
            actors.push(actor);
        }
    }
    #{ kind: kind, height: settings.place[1], actors: actors, wait: () }
}

fn roll_put(piece, place) {
    let actor = put_plain(this.layer, this.scene, piece, place);
    actor.turn_y = this.settings.turn;
    actor
}

// Takes everything away.
fn roll_end() {
    for line in this.shown {
        this.roll_remove(line);
    }
    this.shown.clear();
    this.layer.remove(this.screen);
}
