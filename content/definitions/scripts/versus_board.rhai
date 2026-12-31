// The board of the rules of the versus: the energy of both sides and the time.
// In the functions that change it, `this` is the board.

fn new_versus_board(layer, parts, numbers, settings) {
    let scene = settings.scene;
    let board = #{ layer: layer, settings: settings, state: "away", frame: 0, growth: 0.0, height: 0.0, parts: [], numbers: [], turn: 0.0 };
    // Among those at the same depth, the first parts are over the others.
    parts.reverse();
    for part in parts {
        let actor = put_plain(layer, scene, part.piece, part.place);
        board.parts.push(#{ actor: actor, piece: part.piece, place: part.place });
    }
    board.parts.reverse();
    // The plate opens with its own movement.
    let plate = board.parts[0].actor;
    plate.release();
    plate.play(0);
    plate.speed = 0.0;
    for (number, line) in settings.numbers {
        let place = numbers[line].place;
        let title = put_plain(layer, scene, numbers[line].piece, place);
        let digits = [];
        for rank in 0..number.digits {
            let x = settings.digit.size * (settings.digit.step * rank + number.from);
            let digit = put_plain(layer, scene, settings.digit.piece, [x, place[1], settings.digit.depth]);
            digit.width = settings.digit.size;
            digits.push(digit);
        }
        board.numbers.push(#{ title: title, digits: digits, height: place[1] });
    }
    let without = numbers[settings.numbers.len()];
    board.without = put_plain(layer, scene, without.piece, without.place);
    board.without_height = without.place[1];
    board
}

// Moves the board by one tick. `values` are the energies then the seconds, 0 standing for no limit.
fn board_draw(is_there, values, cursor) {
    let settings = this.settings;
    if is_there {
        this.state = "there";
        this.frame = min(this.frame + 1, settings.open);
        if this.frame == settings.open {
            this.growth = min(this.growth + settings.growth, 1.0);
        }
    } else if this.state == "there" {
        // It goes above the picture, however high it is.
        let spread = this.layer.spread[1];
        this.height += settings.leaving.step * spread;
        if this.height >= settings.leaving.far * spread {
            this.state = "away";
            this.frame = 0;
            this.growth = 0.0;
            this.height = 0.0;
        }
    }
    let is_shown = this.state == "there";
    this.turn -= settings.turn;
    for (part, index) in this.parts {
        let actor = part.actor;
        actor.visible = is_shown;
        if !is_shown {
            continue;
        }
        if index == 0 {
            actor.place(part.place[0], part.place[1] + this.height, part.place[2] + settings.depth);
            actor.frame = this.frame;
            continue;
        }
        let kind = settings.parts[index];
        let height = if kind.follows { settings.heights[cursor] } else { part.place[1] };
        actor.y = height + this.height;
        actor.z = part.place[2] + settings.depth;
        actor.height = this.growth;
        if "lines" in kind {
            actor.look = if cursor in kind.lines { settings.chosen } else { settings.other };
        }
        if kind.turns {
            actor.turn_z = this.turn;
        }
        if "places" in kind {
            // The marks around the number are wider for the energy than for the time.
            let is_time = cursor == settings.time;
            actor.piece = part.piece + if is_time { 1 } else { 0 };
            actor.x = kind.places[if is_time { 1 } else { 0 }];
        }
    }
    for (number, line) in this.numbers {
        let written = min(values[line], settings.numbers[line].most).to_string();
        let first = number.digits.len() - written.len();
        let is_empty = line == settings.time && values[line] == 0;
        number.title.visible = is_shown;
        number.title.y = number.height + this.height;
        number.title.z = settings.title_depth + settings.depth;
        number.title.height = this.growth;
        for (digit, rank) in number.digits {
            digit.visible = is_shown && !is_empty && rank >= first;
            digit.y = number.height + this.height;
            digit.z = settings.digit.depth + settings.depth;
            digit.height = settings.digit.size * this.growth;
            if rank >= first && !is_empty {
                digit.look = parse_int(written.sub_string(rank - first, 1));
            }
        }
    }
    this.without.visible = is_shown && values[settings.time] == 0;
    this.without.y = this.without_height + this.height;
    this.without.z = settings.title_depth + settings.depth;
    this.without.height = this.growth;
}
