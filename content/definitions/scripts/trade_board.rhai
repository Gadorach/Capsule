// The picture of a side of the trade.
// In the functions that change it, `this` is the picture of the side, and `view` is what the side does.

// A layer that shows a part of the screen.
fn new_trade_layer(screen, part) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], screen.values.field_of_view);
    layer.light_with("trade");
    layer.has_haze = false;
    layer.sorted = true;
    layer.part = part;
    layer
}

// A layer for a part of a side, which stays in the middle, goes with one of its ends or joins them.
fn side_layer(layer, settings, kind, piece, place) {
    if kind in settings.reaching {
        let name = piece.to_string();
        let layer = if piece == settings.wall { layer } else { layer.held([0.0, 1.0]) };
        return if name in settings.seams { layer.opened(settings.seams[name]) } else { layer.fitted("reaching") };
    }
    if kind in settings.top {
        return layer.held([0.0, 1.0]);
    }
    if kind in settings.middle {
        return layer;
    }
    let along = place[0] / (-place[2] * settings.slope);
    layer.held([if along < settings.split { -1.0 } else { 1.0 }, 1.0])
}

// What hides a part of the screen.
fn new_trade_shade(screen, part) {
    let layer = screen.layer();
    layer.part = part;
    layer
}

fn new_trade_board(screen, side) {
    let values = screen.values;
    let tables = screen.definitions("tables");
    let layer = new_trade_layer(screen, values.parts[side]);
    let board = #{ side: side, layer: layer, parts: [], gears: [], arrows: [], controllers: [], rows: [], count: 0, is_long: false };
    for row in tables.trade_side.rows {
        let kind = values.kinds.names[row.kind];
        let actor = put(side_layer(layer, values.fitting, kind, row.piece, row.place), "trade", row.piece, row.place);
        let part = #{ kind: kind, number: row.number, actor: actor };
        switch part.kind {
            "side" => actor.look = side,
            "gear" => board.gears.push(actor),
            "message" => {
                // The box of each side has its own place.
                actor.play(0);
                actor.speed = 0.0;
                actor.frame = side;
                board.box = actor;
            }
            "arrow" => {
                actor.turn_z = 180.0 * row.number;
                board.arrows.push(actor);
            }
            "cursor" => board.cursor = #{ actor: actor, height: row.place[1] },
            "controllers" => board.controllers.push(actor),
            _ => board.parts.push(part),
        }
    }
    board
}

// Makes as many rows as the side has room for, with their words.
fn board_fit(screen, words) {
    for row in this.rows {
        for actor in row.actors {
            this.layer.remove(actor);
        }
        words.remove(row.name);
        words.remove(row.letter);
    }
    this.rows = [];
    let values = screen.values;
    let pieces = screen.definitions("tables").trade_row.rows;
    let edge = words.held(side_edge(values, this.side));
    for index in 0..lines_seen(this.layer, values.sides.rows, values.sides.sight, values.rows.gap) {
        let row = new_trade_row(this.layer, values, pieces, index);
        row.row_write(screen, edge, values.message.width * this.side);
        this.rows.push(row);
    }
}

// The words of the list go with the top left of the side.
fn side_edge(values, side) {
    [2.0 * values.parts[side][0] - 1.0, 1.0]
}

// Makes the words of the side, on a layer without depth.
fn board_write(screen, words) {
    let values = screen.values;
    let owner = values.owner;
    let part = values.parts[this.side];
    let edge = words.held(side_edge(values, this.side));
    // What it says stays in the middle.
    let middle = words.held(part_hold(part));
    let left = values.message.width * this.side;
    this.owner = edge.write("messages", "");
    this.owner.x = owner.x + left;
    this.owner.y = -owner.y;
    this.owner.size = owner.size;
    this.owner.advance = owner.advance;
    this.owner.colour = owner.colour;
    this.messages = #{};
    for name in values.messages.keys() {
        let message = values.messages[name];
        let text = middle.text("trade", values.message.group, message.texts[this.side]);
        text.advance = values.message.advance;
        text.x = left + (values.message.width - values.message.advance * text.width) / 2.0;
        text.y = -message.height;
        text.visible = false;
        this.messages[name] = text;
    }
    this.board_fit(screen, words);
}

// Shows what has changed on the side. The counts are those of what it offers.
fn board_show(values, view, counts) {
    let settings = values.board;
    let is_there = view.shows != "nothing";
    for part in this.parts {
        let actor = part.actor;
        switch part.kind {
            "listed" => actor.look = view.list,
            "information" => {
                actor.visible = is_there;
                actor.piece = settings.information[view.information];
                actor.look = view.list;
            }
            "unit" => {
                actor.visible = is_there;
                actor.piece = settings.units[view.list].piece;
                actor.x = settings.units[view.list].x;
            }
            "shown" => {
                actor.visible = is_there;
                if part.number == 2 {
                    actor.look = view.list;
                }
            }
            "player" => {
                actor.visible = is_there;
                actor.look = if view.port == () { 0 } else { view.port };
            }
            "list" => actor.visible = view.shows == "list",
            "count" => {
                actor.visible = is_there;
                actor.look = if part.number < settings.counts.len() {
                    counts[settings.counts[part.number]] % 10
                } else {
                    values.sides.most
                };
            }
        }
    }
    this.owner.visible = is_there;
    let size = if view.shows == "list" { this.rows.len() } else { values.sides.offered_rows };
    this.is_long = is_there && this.count > size;
}

// Moves what moves at each tick. `guests` are the controllers that can act on the side.
fn board_draw(values, view, guests, tick) {
    let settings = values.board;
    for gear in this.gears {
        gear.turn_z = settings.turn * tick;
    }
    this.box.visible = view.box != ();
    if this.box.visible {
        this.box.shape = min(view.box, settings.box.frames);
    }
    let is_open = view.box != () && view.box >= settings.box.message;
    for (controller, number) in this.controllers {
        controller.visible = is_open && number < guests.len();
        if controller.visible {
            controller.look = guests[number];
        }
    }
    let is_told = is_open || view.offer != () && view.offer >= settings.box.offer;
    for name in this.messages.keys() {
        this.messages[name].visible = is_told && name == view.message;
    }
    let is_blinking = tick % settings.arrow.ticks < settings.arrow.shown;
    for arrow in this.arrows {
        arrow.visible = this.is_long && is_blinking;
    }
    let more = this.rows.len() - values.sides.rows;
    this.arrows[1].y = if view.shows == "list" {
        settings.arrow.list + values.rows.gap * more
    } else {
        settings.arrow.offer
    };
    this.board_beat(values.rows, view);
}

// Makes the cursor and the chosen row beat.
fn board_beat(settings, view) {
    let is_there = view.shows == "list" && this.count > 0;
    this.cursor.actor.visible = is_there;
    if !is_there {
        return;
    }
    let row = view.chosen[view.list] - view.first[view.list];
    let turn = (360.0 * view.pulse / settings.beat).to_radians();
    this.cursor.actor.y = this.cursor.height + settings.gap * row;
    this.cursor.actor.opacity = settings.cursor.middle + settings.cursor.swing * cos(turn);
    this.rows[row].row_beat(settings.plate.middle + settings.plate.swing * sin(turn));
}
