// The second page of the records: the battles with each commander, in a list that goes up and down.
// In the functions that change it, `this` is the page.

fn new_records_list(layer, values, records, companion) {
    let settings = values.list;
    let page = #{
        layer: layer,
        records: records,
        rows: [],
        picture: [],
        first: 0,
        // Way of the list, down or up, and its ticks.
        way: 0,
        moved: 0,
        beat: 0,
        up: put(layer, values.scene, settings.arrow.piece, settings.arrow.up),
        down: put(layer, values.scene, settings.arrow.piece, settings.arrow.down),
        state: "gone",
        tick: 0,
    };
    page.down.turn_z = 180.0;
    for index in 0..=settings.shown {
        page.rows.push(new_records_row(layer, values));
    }
    let scene = `companion_${companion}`;
    let picture = settings.picture;
    let aside = layer.held([1.0, 0.0]);
    let shadow = put(aside, scene, picture.piece, picture.shadow);
    shadow.paint(0.0, 0.0, 0.0);
    shadow.opacity = picture.darkness;
    page.picture.push(#{ actor: shadow, x: picture.shadow[0] });
    page.picture.push(#{ actor: put(aside, scene, picture.piece, picture.place), x: picture.place[0] });
    page
}

// The parts of a row, whose numbers change with the commander it shows.
fn new_records_row(layer, values) {
    let settings = values.list;
    let row = #{ parts: [], names: [], numbers: [] };
    for (part, index) in settings.pieces {
        let around = if index == 0 { layer.opened(settings.seam) } else { layer.held([part.side, 0.0]) };
        row.parts.push(records_part(put(around, values.scene, part.piece, part.place), part.place));
    }
    for commander in 0..values.commanders {
        let place = settings.name.place;
        row.names.push(records_part(put(layer.held([-1.0, 0.0]), values.scene, settings.name.piece + commander, place), place));
    }
    for number in settings.numbers {
        let digits = [];
        let around = layer.held([number.side, 0.0]);
        for digit in page_digits(around, values, number, settings.gap, settings.depth) {
            digit.size = settings.size;
            digits.push(records_part(digit, [digit.x, digit.y]));
        }
        row.numbers.push(#{ tells: number.tells, digits: digits });
    }
    row
}

fn records_part(actor, place) {
    #{ actor: actor, x: place[0], y: place[1] }
}

// Goes on by a tick, and tells whether the page is gone.
fn list_update(values) {
    let settings = values.list;
    this.tick += 1;
    if this.way != 0 {
        this.moved += 1;
        if this.moved > settings.scroll {
            this.first += max(this.way, 0);
            this.way = 0;
        }
    }
    let wait = this.list_show(values);
    if this.tick < wait + values.slide {
        return false;
    }
    if this.state == "arriving" {
        this.state = "there";
    }
    this.state == "leaving"
}

// Shows everything where it is, and tells when the rows start to move.
fn list_show(values) {
    let settings = values.list;
    let wait = if this.state == "leaving" { settings.waits.rows_back } else { settings.waits.rows };
    let share = page_share(this.state, this.tick, wait, values.slide);
    for index in 0..this.rows.len() {
        this.list_show_row(values, index, share);
    }
    let picture_share = page_share(this.state, this.tick, settings.waits.picture, values.slide);
    for part in this.picture {
        part.actor.visible = picture_share != ();
        if picture_share != () {
            part.actor.x = part.x + this.list_far(settings) * picture_share;
        }
    }
    this.list_show_arrows(values);
    wait
}

fn list_show_row(values, index, share) {
    let settings = values.list;
    let row = this.rows[index];
    let commander = this.first + index;
    let is_shown = share != () && commander < values.commanders;
    let x = if share == () { 0.0 } else { this.list_far(settings) * share };
    let y = this.list_rise(settings, index) - settings.height * index;
    for part in row.parts {
        records_show(part, is_shown, x, y);
    }
    for (name, number) in row.names {
        records_show(name, is_shown && number == commander, x, y);
    }
    for number in row.numbers {
        let actors = number.digits.map(|part| part.actor);
        page_number(actors, records_count(this.records[number.tells], commander + 1));
        for part in number.digits {
            records_show(part, is_shown && part.actor.visible, x, y);
        }
    }
}

// How far the page goes to be outside a picture of any width, even what goes with its left side.
fn list_far(settings) {
    settings.far * (2.0 * this.layer.spread[0] - 1.0)
}

fn records_show(part, is_shown, x, y) {
    part.actor.visible = is_shown;
    part.actor.x = part.x + x;
    part.actor.y = part.y + y;
}

// How far above its place a row is while the list goes up or down.
fn list_rise(settings, index) {
    let is_last = index == settings.shown;
    let leap = if index == 0 || is_last { settings.leap } else { settings.height };
    let below = if is_last { settings.height - settings.leap } else { 0.0 };
    let share = eased(this.moved, settings.scroll);
    if this.way > 0 {
        below + leap * share
    } else if this.way < 0 {
        below + leap * (1.0 - share)
    } else {
        below
    }
}

fn list_show_arrows(values) {
    let arrow = values.list.arrow;
    let is_there = this.state == "there" && this.beat < arrow.shown;
    this.up.visible = is_there && this.first > 0;
    this.down.visible = is_there && this.first < values.commanders - values.list.shown;
}

// Goes up or down when the player asks for it, and tells whether it does.
fn list_move(screen, values) {
    this.beat = (this.beat + 1) % values.list.arrow.beat;
    if screen.repeated("down") && this.first < values.commanders - values.list.shown {
        this.way = 1;
    } else if screen.repeated("up") && this.first > 0 {
        this.way = -1;
        this.first -= 1;
    } else {
        return false;
    }
    this.moved = 0;
    this.beat = 0;
    true
}

// Whether the player can read the list.
fn list_is_still() {
    this.state == "there" && this.way == 0
}

fn list_open() {
    this.first = 0;
    this.way = 0;
    this.beat = 0;
    this.page_go("arriving");
}
