// What the players of a party choose before a battle: the card of each one, their force and its first borgs.
// In these functions, `this` is the board.

fn forces_draw(half, top, bottom) {
    let lobby = this.look.lobby;
    let look = this.look.picks;
    let side = lobby.side;
    let high = min(top - bottom - lobby.margin, lobby.highest);
    let wide = min(half[0] * 2.0 - lobby.margin * 2.0, lobby.most);
    let long = (wide - lobby.gap) / 2.0;
    let rows = 1;
    for one in this.facts.sides {
        rows = max(rows, one.picks.len());
    }
    let most = look.most + if this.facts.sides.some(|one| one.picks.some(|pick| pick.stage != ())) { this.stage_room() } else { 0.0 };
    let step = min((high - side.head - side.inside * 2.0) / rows, most);
    let whole = side.head + side.inside * 2.0 + step * rows;
    let highest = (top + bottom + whole) / 2.0;
    for (one, number) in this.facts.sides {
        let left = -wide / 2.0 + number * (long + lobby.gap);
        this.sheet_between([left, left + long], highest, highest - whole, one.tint);
        this.side_head(one, left, long, highest);
        for (pick, index) in one.picks {
            this.pick_draw(pick, [left + long / 2.0, highest - side.head - side.inside - (index + 0.5) * step], [long - side.inside * 2.0, step - side.card.gap]);
        }
    }
}

// How high the stage of a player is, with its name.
fn stage_room() {
    let look = this.look.picks;
    look.force.height + look.stage + look.gap * 3.0
}

// The force of one player under their card, then the stage they want when it is asked.
fn pick_draw(pick, place, size) {
    let look = this.look.picks;
    let under = if pick.stage != () { this.stage_room() } else { 0.0 };
    let card = min(size[1] - look.force.height - look.borg.height - look.gap * 2.0 - under, this.look.lobby.side.card.most);
    let height = place[1] + size[1] / 2.0 - card / 2.0;
    this.card_draw([place[0], height], [size[0], card], pick.who, pick.is_ready);
    height -= card / 2.0 + look.gap + look.force.height / 2.0;
    let pill = this.pill_draw(pick, 0, [place[0], height], size[0]);
    this.sheets.page.sheet_words(pick.force, [place[0], height], look.force, pill.colour, pill.wide);
    height -= look.force.height / 2.0 + look.gap + look.borg.height / 2.0 + look.borg.lift;
    let count = min(pick.units.len(), (size[0] / look.borg.width).floor().to_int());
    let across = place[0] - (count - 1) * look.borg.width / 2.0;
    for index in 0..count {
        let icon = pick.units[index];
        if icon == () {
            continue;
        }
        let actor = this.sheets.page.sheet_icon(icon, [across + index * look.borg.width, height], look.borg.size);
        if index >= pick.paid {
            // The energy does not pay for it.
            actor.opacity = look.borg.unpaid;
        }
    }
    if pick.stage != () {
        height = place[1] - size[1] / 2.0 + under - look.gap - look.force.height / 2.0;
        let pill = this.pill_draw(pick, 1, [place[0], height], size[0]);
        this.stage_write(pick.stage.number, [place[0], height], look.force, pill.colour, look.force.height, pill.wide);
        height -= look.force.height / 2.0 + look.gap + look.stage / 2.0;
        let area = this.look.lobby.stage_picture.area;
        this.stage_draw(pick.stage.number, [place[0], height], [look.stage * area[2] / area[3], look.stage]);
    }
}

// Where what a player has chosen is written, `row` being its place among what they choose, with an arrow on each side while
// they are on it. Gives the colour of the words and the room they have.
fn pill_draw(pick, row, place, size) {
    let look = this.look.picks;
    let wide = size - look.force.arrows * 2.0;
    let is_on = pick.is_player && pick.row == row;
    let colours = if !pick.is_player { ["faint", "dim"] } else if is_on || pick.is_ready { ["sun", "ink"] } else { ["bar", "light"] };
    this.sheets.page.sheet_box(place, [wide, look.force.height], colours[0]);
    if is_on && !pick.is_ready {
        for side in [-1, 1] {
            let arrow = this.sheets.page.sheet_shape(this.look.shapes.arrow, [place[0] + side * (size - look.force.arrows) / 2.0, place[1]], this.look.line.arrow.size, "sun");
            arrow.turn_z = if side < 0 { 180.0 } else { 0.0 };
        }
    }
    #{ colour: colours[1], wide: wide - look.force.height }
}
