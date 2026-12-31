// What is written in front of the room of the versus: the words of each page, what the buttons do and the files.
// In the functions that change it, `this` is the whole of them. A page `is_there`, then it `is_active`.

fn new_versus_words(layer, hints, settings) {
    let scene = settings.scene;
    let words = #{
        layer: layer,
        settings: settings,
        words: [],
        hints: [],
        counts: [],
        tick: 0,
        veil: put_plain(layer.fitted("stretched"), scene, settings.veil.piece, [0.0, 0.0, settings.veil.depth]),
        darkness: 0.0,
    };
    for word in settings.words {
        words.words.push(new_menu_word(layer.held(word.hold), scene, word.piece, word.place, word.delay));
    }
    for hint in hints {
        words.hints.push(new_menu_hint(layer, scene, hint, settings.hints));
    }
    for count in settings.counts.kinds {
        let actors = [];
        for piece in count.pieces {
            let actor = put(layer, scene, piece, count.place);
            actor.play(0);
            actor.speed = 0.0;
            actor.turn_x = 0.0;
            actor.turn_y = 0.0;
            actor.turn_z = 0.0;
            actors.push(actor);
        }
        let follows = count.follows;
        words.counts.push(#{ actors: actors, page: count.page, follows: follows, open: 0, more: 0, count: 0, opacity: 0.0 });
    }
    words
}

// Moves everything by one tick. `pages` are the pages, `files` how many files are loaded, `is_busy` tells whether
// one is being loaded or the player asks to leave, and `asks` whether the player asks to leave.
fn words_draw(pages, files, is_busy, asks) {
    let settings = this.settings;
    this.tick += 1;
    for index in 0..this.words.len() {
        this.words[index].word_draw(pages[settings.words[index].page].is_there, settings.beat, settings.fading);
    }
    let is_second = this.tick / settings.hints.ticks % 2 == 1;
    let active = pages_that(pages, "is_active");
    for index in 0..this.hints.len() {
        this.hints[index].hint_draw(active, settings.hints, is_second);
    }
    for index in 0..this.counts.len() {
        this.counts[index].count_draw(pages[this.counts[index].page].is_active, files, is_busy, settings.counts);
    }
    let veil = settings.veil;
    this.darkness = step_to(this.darkness, if asks || pages.rules.is_there { 1.0 } else { 0.0 }, veil.step);
    this.veil.visible = this.darkness > 0.0;
    this.veil.look = this.darkness;
    if pages.rules.is_there {
        this.veil.z = veil.depth;
    } else if asks {
        this.veil.z = veil.near;
    }
}

// The number of files opens with its page, and jumps when it changes.
fn count_draw(is_active, files, is_busy, settings) {
    if is_active {
        this.open = min(this.open + 1, settings.open);
        this.opacity = 1.0;
        if this.follows {
            if this.more == settings.more && this.count != files {
                this.count = files;
            }
            this.more = step_to(this.more, if is_busy { settings.more } else { 0 }, 1);
        }
    } else {
        this.opacity -= settings.fading;
        if this.opacity <= 0.0 {
            this.opacity = 0.0;
            this.open = 0;
        }
    }
    for actor in this.actors {
        actor.visible = this.open > 0 && this.opacity > 0.0;
        actor.look = this.count;
        actor.frame = this.open + this.more;
        actor.opacity = this.opacity;
    }
}
