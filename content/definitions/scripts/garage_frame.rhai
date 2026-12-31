// What is around every page of the garage: the frame, the buttons and the title.
// In these functions, `this` is the garage.

fn frame_open(screen) {
    let settings = screen.values.frame;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], screen.values.desk.field_of_view);
    layer.light_with("deck");
    layer.has_haze = false;
    layer.sorted = true;
    layer.fit = "reaching";
    this.frame_layer = layer;
    let top = layer.held(settings.title.hold);
    let bottom = layer.held([0.0, -1.0]);
    for part in settings.parts {
        put_straight(bottom, "deck", part.piece, part.place);
    }
    this.hints = [];
    let rows = screen.definitions("tables")[settings.hints].rows;
    let places = screen.definitions("tables")[settings.hint_places].rows;
    for (row, index) in rows {
        for part in settings.hint_order {
            let piece = row.pieces[part];
            if piece < 0 {
                continue;
            }
            let shift = settings.hint_parts[part];
            let x = if "place" in places[index] { places[index].place[0] } else { places[index].x };
            let place = [x + shift[0], row.place[1] + shift[1], row.place[2] + shift[2]];
            this.hints.push(#{
                actor: put_straight(bottom.fitted("whole"), "deck", piece, place),
                piece: piece,
                page: row.page,
                row: index,
                part: part,
            });
        }
    }
    this.title = [];
    for part in settings.title.parts {
        let place = [];
        for (along, axis) in part.place {
            place.push(settings.title.place[axis] + along);
        }
        let around = if "opens" in part { list_side(layer, screen.values.list, part) } else { top };
        this.title.push(put_straight(around, "deck", part.piece, place));
    }
    this.title[settings.title.arrows[1]].turn_z = 180.0;
    this.title_height = 0.0;
    this.frame_tick = 0;
}

fn frame_update(screen) {
    let settings = screen.values.frame;
    this.frame_tick += 1;
    let page = settings.pages[this.page];
    let is_second = this.frame_tick / settings.hint_blink % 2 == 1;
    for hint in this.hints {
        hint.actor.visible = hint.page == page;
        if hint.part == 0 {
            hint.actor.piece = if is_second { hint.piece + 1 } else { hint.piece };
        } else if hint.row == settings.carrying_hint && hint.part == settings.carrying_part {
            hint.actor.piece = if this.carried > 0 { hint.piece + 1 } else { hint.piece };
        }
    }
    this.frame_move_title(settings.title);
}

// The title goes away with the ring, and its pictures follow the page.
fn frame_move_title(settings) {
    let wanted = if this.page == "main" && this.hides_ring { settings.far } else { 0.0 };
    if this.page == "main" {
        this.title_height = approach(this.title_height, wanted, settings.speed);
    } else {
        this.title_height = wanted;
    }
    let page = if this.page in settings.pages { settings.pages[this.page] };
    let shows_arrows = this.frame_tick % settings.arrow_ticks < settings.arrow_shown;
    for (actor, index) in this.title {
        let part = settings.parts[index];
        actor.y = settings.place[1] + part.place[1] + this.title_height;
        actor.visible = page != () && (index > 0 || page > 0) && (!(index in settings.arrows) || shows_arrows);
        if page != () && index <= settings.name {
            actor.look = page;
        }
        if page != () && index == settings.name {
            actor.piece = part.piece + page;
        }
    }
}

// Goes from a number to another one by a step at most.
fn approach(from, to, step) {
    if abs(to - from) <= step { to } else if to > from { from + step } else { from - step }
}
