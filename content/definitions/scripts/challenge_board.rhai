// Everything the challenge shows while its players choose.
// In these functions, `this` is the whole screen.

fn challenge_show(screen, values) {
    let tables = screen.definitions("tables");
    let scene = values.scene;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with(scene);
    layer.has_haze = false;
    layer.sorted = true;
    screen.background(0.0, 0.0, 0.0);

    let back = layer.fitted("covering").actor(scene, values.back.piece);
    back.play(0);
    back.speed = 0.0;
    for look in values.back.looks {
        if look.page == this.page {
            back.look = look.look;
        }
    }
    let board = #{ back: back, words: [], hints: [], darkness: 0.0, arrow_tick: 0, shown: () };
    for word in tables.challenge_words.rows {
        let shown = new_menu_word(layer, scene, word.piece, word.place, 0);
        shown.pages = word.pages;
        board.words.push(shown);
    }
    let hints = values.hints;
    for hint in tables.challenge_hints.rows {
        hint.place = [hint.x, hints.place[0], hints.place[1]];
        board.hints.push(new_menu_hint(layer, scene, hint, hints));
    }
    board.number = new_challenge_number(layer, scene, tables.challenge_number.rows[0], values.number);
    board.courses = new_challenge_courses(layer, scene, tables, values.courses);
    board.players = new_challenge_players(layer, scene, tables, values.players);
    board.box = new_challenge_box(layer, scene, tables.challenge_box.rows, values.box);
    board.view = new_force_view(layer, scene, values.texts, tables.force_look, values.force);
    board.arrows = put_plain(layer, scene, values.arrows.piece, values.arrows.place);
    board.veil = put_plain(layer.fitted("stretched"), scene, values.veil.piece, [0.0, 0.0, values.veil.depth]);
    board.random = screen.translate(tables.random_force.rows[0].text);
    this.board = board;
    this.question = new_menu_question(layer, scene, tables.menu_question);
    this.challenge_draw(screen, values);
}

// Moves everything by one tick.
fn challenge_draw(screen, values) {
    let pages = this.pages;
    let joined = this.players.len();
    this.back_draw(values.back);
    let there = pages_that(pages, "is_there");
    for index in 0..this.board.words.len() {
        let is_there = is_among(this.board.words[index].pages, values.hints.pages, there);
        this.board.words[index].word_draw(is_there, values.words.beat, values.words.fading);
    }
    let active = pages_that(pages, "is_active");
    let is_second = this.tick / values.hints.ticks % 2 == 1;
    for index in 0..this.board.hints.len() {
        this.board.hints[index].hint_draw(active, values.hints, is_second);
    }
    this.board.number.number_draw(pages.loading.is_active, joined, this.is_pair);
    this.board.courses.courses_draw(pages.course, this.course, joined > 0);
    this.board.players.players_draw(pages.players, this.is_pair, joined);
    this.board.players.marks_draw(this.is_pair, this.players.map(|player| player.port));
    this.board.box.box_draw(pages.loading, joined);
    this.force_draw(screen, values, pages.force);
    this.question.question_draw(this.asks, this.answer, this.is_sure, this.tick);
    let veil = values.veil;
    this.board.darkness = step_to(this.board.darkness, if this.asks { 1.0 } else { 0.0 }, veil.step);
    this.board.veil.visible = this.board.darkness > 0.0;
    this.board.veil.look = this.board.darkness;
}

// The background changes little by little to the picture of each page.
fn back_draw(settings) {
    for look in settings.looks {
        if this.pages[look.page].is_there {
            this.board.back.look = step_to(this.board.back.look, look.look, settings.step);
        }
    }
    this.board.back.frame = this.tick % settings.ticks;
}

// The force the player looks at, between arrows that blink.
fn force_draw(screen, values, page) {
    let player = this.chooser();
    if player < this.files.len() {
        let shown = [player, this.players[player].force];
        if shown != this.board.shown {
            this.board.shown = shown;
            let force = this.chosen_force();
            let paid = if force == () { 0 } else { this.challenge_paid(screen, force) };
            this.board.view.view_shows(screen.definitions("borgs"), force, paid, this.board.random);
        }
    }
    this.board.view.view_draw(page.is_there);
    let settings = values.arrows;
    let is_blinking = page.is_active || page.is_there && page.is_accepted;
    let ticks = if page.is_active { settings.ticks.active } else { settings.ticks.accepted };
    this.board.arrows.visible = is_blinking && this.board.arrow_tick / ticks % 2 == 0;
    this.board.arrow_tick = if is_blinking { this.board.arrow_tick + 1 } else { 0 };
}
