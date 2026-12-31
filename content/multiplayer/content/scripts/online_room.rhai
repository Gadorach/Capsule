// The room of a party: the sides with the cards of their players, what the players write, the stage and the rules.
// In these functions, `this` is the board.

fn lobby_draw(half, top, bottom) {
    let look = this.look.lobby;
    let right = min(half[0] - look.margin, look.most / 2.0);
    let is_tall = top - bottom > half[0] * 2.0;
    let high = min(top - bottom - look.margin, if is_tall { look.tallest } else { look.highest });
    top = (top + bottom + high) / 2.0;
    bottom = top - high;
    if is_tall {
        // The room is over the talk, which has the whole width.
        let low = this.sides_draw([-right, right], top, high * look.side.share) - look.gap;
        let split = right - look.column - look.gap;
        let end = 0.0;
        if this.facts.stage == () {
            end = min(this.rules_draw([-right, split], low), this.duties_draw([right - look.column, right], low));
        } else {
            end = this.duties_draw([right - look.column, right], this.rules_draw([right - look.column, right], low) - look.gap);
            this.place_draw([-right, split], low, end);
        }
        this.talk_draw([-right, right], end - look.gap, bottom);
        return;
    }
    let split = right - look.column - look.gap;
    let low = this.sides_draw([-right, split], top, high * look.side.share) - look.gap;
    if this.facts.stage == () {
        this.talk_draw([-right, split], low, bottom);
    } else {
        let stage = min(look.stage.most, (split + right) * look.stage.share);
        this.talk_draw([-right, split - stage - look.gap], low, bottom);
        this.place_draw([split - stage, split], low, bottom);
    }
    this.duties_draw([right - look.column, right], this.rules_draw([right - look.column, right], top) - look.gap);
}

// A sheet between two sides and two heights.
fn sheet_between(across, top, bottom, edge) {
    let size = [across[1] - across[0], top - bottom];
    let place = [(across[0] + across[1]) / 2.0, (top + bottom) / 2.0];
    let round = this.look.panel.round;
    this.sheets.page.sheet_box(place, size_grown(size, this.look.card.edge), edge, round);
    this.sheets.page.sheet_box(place, size, "panel", round);
}

// The sides next to each other, and gives how low they go.
fn sides_draw(across, top, room) {
    let look = this.look.lobby.side;
    let gap = this.look.lobby.gap;
    let sides = this.facts.sides;
    // The cards of the only side are on two columns.
    let columns = if sides.len() == 1 { 2 } else { 1 };
    let rows = 1;
    for side in sides {
        rows = max(rows, (side.cards.len() + columns - 1) / columns);
    }
    let around = look.head + look.inside * 2.0;
    let height = max(look.card.least, min((room - around) / rows - look.card.gap, look.card.most));
    let bottom = top - around - rows * (height + look.card.gap) + look.card.gap;
    let wide = (across[1] - across[0] - gap * (sides.len() - 1)) / sides.len();
    for (side, number) in sides {
        let left = across[0] + number * (wide + gap);
        this.sheet_between([left, left + wide], top, bottom, side.tint);
        this.side_head(side, left, wide, top);
        let long = (wide - look.inside * 2.0 - gap * (columns - 1)) / columns;
        for (card, index) in side.cards {
            let place = [
                left + look.inside + long / 2.0 + (index % columns) * (long + gap),
                top - look.head - look.inside - height / 2.0 - (index / columns) * (height + look.card.gap),
            ];
            this.card_draw(place, [long, height], card.who, card.line == this.line);
            if card.line >= 0 {
                this.board_zone("button", card.line, place, [long, height]);
            }
        }
    }
    bottom
}

// The name of a side and its energy, over its players.
fn side_head(side, left, wide, top) {
    let look = this.look.lobby.side;
    let middle = top - look.head / 2.0;
    this.sheets.page.sheet_box([left + wide / 2.0, middle], [wide, look.head], side.tint, this.look.card.round);
    this.sheets.page.sheet_words(side.words, [left + look.head / 2.0, middle], look.word, "light", wide / 2.0);
    this.sheets.page.sheet_words_to(side.energy, [left + wide - look.head / 2.0, middle], look.word, "sun", wide / 2.0);
}

// The last things that the players have written, over what this one writes.
fn talk_draw(across, top, bottom) {
    let lobby = this.look.lobby;
    let look = lobby.talk;
    this.sheet_between(across, top, bottom, "edge");
    let left = across[0] + lobby.inside;
    let most = across[1] - across[0] - lobby.inside * 2.0;
    let place = this.lines.index_of(|line| line.id == "talk");
    let height = bottom + lobby.inside + look.height / 2.0;
    let middle = (across[0] + across[1]) / 2.0;
    let is_chosen = place == this.line;
    let written = this.lines[place].note;
    if is_chosen {
        this.sheets.page.sheet_box([middle, height], size_grown([most, look.height], 1.5), "sun");
    }
    this.sheets.page.sheet_box([middle, height], [most, look.height], "well");
    this.board_zone("button", place, [middle, height], [most, look.height]);
    let side = look.height / 2.0;
    if written == "" && !is_chosen {
        this.sheets.page.sheet_words(this.lines[place].words, [left + side, height], look, "dim", most - look.height);
    } else {
        this.sheets.page.sheet_words(written, [left + side, height], look, "light", most - look.height);
    }
    if is_chosen {
        let wide = min(this.sheets.page.sheet_width(written, look), most - look.height);
        this.caret_draw([left + side + wide + this.look.caret.size[0] * 2.0, height]);
    }
    let said = this.facts.said;
    let lowest = height + look.height / 2.0 + look.step * 0.8;
    let count = min(said.len(), max(0, ((top - lowest) / look.step).floor().to_int()));
    for index in 0..count {
        let line = said[said.len() - 1 - index];
        let at = lowest + index * look.step;
        let beside = if line.name == "" { 0.0 } else { this.sheets.page.sheet_width(line.name, look) + look.step / 2.0 };
        this.sheets.page.sheet_words(line.name, [left, at], look, "sun", most / 2.0);
        this.sheets.page.sheet_words(line.text, [left + beside, at], look, if line.name == "" { "dim" } else { "light" }, most - beside);
    }
}

// The stage of the next battle, with its name.
fn place_draw(across, top, bottom) {
    let lobby = this.look.lobby;
    let look = lobby.stage_picture;
    this.sheet_between(across, top, bottom, "edge");
    let middle = (across[0] + across[1]) / 2.0;
    let wide = across[1] - across[0] - lobby.inside * 2.0;
    let room = top - bottom - lobby.inside * 2.0 - lobby.rule.step;
    let high = min(wide * look.area[3] / look.area[2], room);
    let height = (top + bottom + lobby.rule.step) / 2.0;
    let stage = this.facts.stage;
    this.stage_draw(stage.number, [middle, height], [high * look.area[2] / look.area[3], high]);
    this.stage_write(stage.number, [middle, bottom + lobby.inside + lobby.rule.step / 2.0], look.word, "light", look.name.height, wide);
}

// What the battle is played with. Gives how low it goes.
fn rules_draw(across, top) {
    let lobby = this.look.lobby;
    let look = lobby.rule;
    let rules = this.facts.rules;
    let bottom = top - rules.len() * look.step - lobby.inside * 2.0;
    this.sheet_between(across, top, bottom, "edge");
    let wide = across[1] - across[0] - lobby.inside * 2.0;
    for (rule, index) in rules {
        let height = top - lobby.inside - (index + 0.5) * look.step;
        this.sheets.page.sheet_words(rule.words, [across[0] + lobby.inside, height], look.word, "sun", wide / 2.0);
        this.sheets.page.sheet_words_to(rule.value, [across[1] - lobby.inside, height], look.word, "light", wide / 2.0);
    }
    bottom
}

// The buttons of the room, one of which is the side the player goes to. Gives how low they go.
fn duties_draw(across, top) {
    let look = this.look.lobby.button;
    let middle = (across[0] + across[1]) / 2.0;
    let wide = across[1] - across[0];
    let index = 0;
    for (line, place) in this.lines {
        if "group" in line || line.id == "talk" {
            continue;
        }
        let height = top - (index + 0.5) * look.step;
        index += 1;
        if "choices" in line {
            let room = this.look.line.room;
            let is_chosen = place == this.line;
            if is_chosen {
                this.sheets.page.sheet_box([middle, height], [wide + 6.0, look.height + 6.0], "bar");
            }
            this.board_zone("line", place, [middle, height], [wide, look.step]);
            this.sheets.page.sheet_words(line.name, [across[0] + look.height / 2.0, height], this.look.lobby.rule.word, "light", wide - room - look.height / 2.0);
            this.rows_sides(line, place, [across[1] - room / 2.0, height]);
        } else {
            this.button_draw(place, [middle, height], [wide, look.height]);
        }
    }
    top - index * look.step
}
