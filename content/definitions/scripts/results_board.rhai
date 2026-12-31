// What a player reads of the results, in a view of the screen.
// In the functions that change it, `this` is the board.

fn new_results_board(settings, layer, about) {
    let board = #{
        settings: settings,
        layer: layer,
        seat: about.seat,
        is_player: about.is_player,
        port: about.port,
        is_won: about.is_won,
        rows: [],
        awards: (),
        word: (),
        speakers: (),
        prompt: (),
        arrows: (),
        plate: (),
        state: "telling",
        // Line the player reads first, and those it goes from and to.
        line: 0.0,
        lines: [0, 0],
        wait: 0,
        height: settings.board.height,
        is_read: false,
    };
    if settings.shows == "lines" {
        board.rows = new_results_rows(settings, layer, about.sums);
        if "hidden" in settings.board {
            board.lines[1] = settings.board.hidden + board.rows.len() - settings.lines.kinds.len() + 1;
        }
    } else {
        board.awards = new_results_medals(settings, layer, about.awards, about.order);
        board.board_put_word();
        board.board_put_prompt();
    }
    if settings.speaks {
        board.board_put_word();
    }
    board
}

fn board_put_word() {
    this.word = new_results_word(this.settings, this.layer, this.is_won);
}

fn board_put_prompt() {
    if this.is_player {
        this.prompt = new_results_prompt(this.settings, this.layer.held(this.settings.prompt.hold));
        if this.settings.shows == "lines" {
            this.arrows = new_results_arrows(this.settings, this.layer);
        }
    }
}

fn board_update(screen) {
    if this.word != () {
        this.word.word_update(screen, this.layer);
    }
    if this.speakers != () {
        this.speakers.speakers_update(screen);
    }
    let is_told = if this.settings.shows == "lines" { this.board_tell_rows() } else { this.board_tell_awards() };
    if this.state == "telling" && is_told {
        this.state = "told";
        if this.settings.shows == "lines" {
            if this.word == () {
                this.board_put_word();
            }
            this.board_put_prompt();
        }
    } else if this.is_player && this.state != "read" {
        this.board_listen(battle_pad(screen, this.port), screen);
    }
    if this.state == "read" {
        this.height += this.settings.board.leaving;
    }
    if this.prompt != () {
        this.prompt.prompt_update(!this.is_read);
        if this.arrows != () {
            this.arrows.arrows_update(!this.is_read, [this.line.floor() > this.lines[0], this.line.floor() < this.lines[1]]);
        }
    }
}

fn board_tell_rows() {
    let is_told = true;
    for position in 0..this.rows.len() {
        is_told = this.rows[position].row_update(this.settings.lines, this.height) && is_told;
    }
    is_told
}

fn board_tell_awards() {
    let is_told = this.awards.medals_update(this.layer, this.height, this.is_read);
    if is_told && this.state == "telling" {
        this.lines[0] = min(this.settings.awards.seen - this.awards.names.len(), 0);
    }
    is_told
}

// The player goes through the lines, then goes on.
fn board_listen(pad, screen) {
    if this.state == "telling" {
        return;
    }
    let is_accepted = pad.pressed("confirm") || pad.pressed("start");
    if this.state != "last" {
        this.board_read(pad);
    }
    if !is_accepted {
        return;
    }
    if !this.settings.speaks || this.state == "last" {
        this.state = "read";
        this.is_read = true;
        return;
    }
    if this.state == "told" && this.speakers != () && this.speakers.speakers_answer(screen) {
        this.state = "answered";
        return;
    }
    // The word and those who speak leave before the board.
    this.state = "last";
    this.word.is_leaving = true;
    if this.speakers != () {
        this.speakers.is_leaving = true;
    }
}

fn board_read(pad) {
    let settings = this.settings.board.reading;
    if pad.pressed("up") || pad.pressed("down") {
        this.line += if pad.pressed("up") { -1.0 } else { 1.0 };
        this.wait = settings.wait;
    }
    if this.wait > 0 {
        this.wait -= 1;
    } else if pad.held("up") {
        this.line -= settings.held;
    } else if pad.held("down") {
        this.line += settings.held;
    }
    this.line = min(max(this.line, this.lines[0].to_float()), this.lines[1].to_float());
    let step = if this.settings.shows == "lines" { -this.settings.lines.step } else { this.settings.awards.step };
    let height = this.settings.board.height + this.line.floor() * step;
    let gap = height - this.height;
    this.height += min(max(gap, -settings.pace), settings.pace);
}
