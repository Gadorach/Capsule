// The cards of the players, made of pictures of the disc: what is behind them, their character, their name and a line.
// In the functions that draw, `this` is the board.

// What a card shows of a player. One whose `card` is not known has a plain one.
fn new_card(name, line, card, edge) {
    #{ name: name, line: line, card: card, edge: edge, colour: if card == () { "dim" } else { "light" } }
}

fn card_draw(place, size, who, is_chosen) {
    let look = this.look.card;
    if size[1] < look.least {
        who.line = "";
    }
    let edge = if is_chosen { "light" } else { who.edge };
    this.sheets.page.sheet_box([place[0], place[1] - look.edge / 2.0], size_grown(size, look.edge * 1.5), "rule", look.round + look.edge);
    this.sheets.page.sheet_box(place, size_grown(size, look.edge), edge, look.round + look.edge);
    if who.card == () {
        this.sheets.page.sheet_box(place, size, "well", look.round);
    } else {
        this.card_back(place, size, who.card.back);
        this.card_character(place, size, who.card.figure);
    }
    let left = place[0] - size[0] / 2.0 + size[1] * look.side;
    let most = size[0] - size[1] * look.side * 2.0;
    let height = if who.line == "" { 0.0 } else { look.name.height * size[1] };
    let name = #{ style: look.name.style, size: look.name.size * size[1] };
    if who.card != () && who.name != "" {
        // The name is read over any picture.
        let wide = min(this.sheets.page.sheet_width(who.name, name), most) + size[1] * look.side * 2.0;
        let shade = this.sheets.page.sheet_box([place[0] - size[0] / 2.0 + wide / 2.0, place[1]], [wide, size[1]], "rule", look.round);
        shade.opacity = look.shade;
    }
    this.sheets.page.sheet_words(who.name, [left, place[1] + height], name, who.colour, most);
    let line = #{ style: look.line.style, size: look.line.size * size[1] };
    this.sheets.page.sheet_words(who.line, [left, place[1] + look.line.height * size[1]], line, "sun", most);
}

// The picture that is behind, of which as much is seen as the card is high.
fn card_back(place, size, id) {
    let backs = this.look.backs;
    let back = backs[backs.index_of(|back| back.id == id)];
    let high = max(1, (back.width * size[1] / size[0]).round().to_int());
    this.sheets.page.sheet_picture(back.picture, [back.corner[0], back.corner[1], back.width, high], place, size);
}

// The head and the shoulders of a character, on the right of the card.
fn card_character(place, size, id) {
    let look = this.look.character;
    let figures = this.look.figures;
    let figure = figures[figures.index_of(|figure| figure.id == id)];
    let scale = size[1] / figure.height;
    let wide = min(look.size[0], (size[0] * look.share / (scale * look.stretch)).to_int());
    let left = max(0, min(figure.head[0] - wide / 2, look.size[0] - wide));
    let top = max(0, min(figure.head[1] - figure.height / 2, look.size[1] - figure.height));
    let shown = [wide * scale * look.stretch, size[1]];
    let across = place[0] + (size[0] - shown[0]) / 2.0;
    this.sheets.page.sheet_picture(figure.picture, [left, top, wide, figure.height], [across, place[1]], shown);
}

// A stage as the versus of the disc shows it, or what stands for the luck there.
fn stage_draw(number, place, size) {
    let look = this.look.lobby.stage_picture;
    let shown = number ?? look.luck;
    let picture = #{ scene: #{ file: look.scene }, piece: look.first + shown };
    if shown in look.second.stages {
        // Once turned, the picture goes to the left of its corner and over it.
        let actor = this.sheets.page.sheet_picture(picture, look.second.area, [place[0] + size[0], place[1] - size[1]], size);
        actor.turn_z = look.second.turn;
    } else {
        this.sheets.page.sheet_picture(picture, look.area, place, size);
    }
}

// The name of a stage, which the disc only has in a picture.
fn stage_title(look, number) {
    let area = look.name.area;
    #{
        picture: #{ scene: #{ file: look.scene }, piece: look.name.piece },
        area: [area[0], area[1] + number * area[3], area[2], area[3]],
    }
}

// Writes the name of a stage, or the word for the luck.
fn stage_write(number, place, style, colour, high, wide) {
    let look = this.look.lobby.stage_picture;
    if number == () {
        this.sheets.page.sheet_words(this.words.any_stage, place, style, colour, wide);
    } else {
        let title = stage_title(look, number);
        this.sheets.page.sheet_picture(title.picture, title.area, place, [high * title.area[2] / title.area[3], high]);
    }
}
