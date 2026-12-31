// Characters that talk: their portraits, their words, the notices and the picture of the place.
// In the functions that change it, `this` is the scene.

fn new_story_scene(settings, layer) {
    let portraits = [];
    for portrait in settings.portraits {
        portraits.push(#{ figure: (), shown: (), state: "away", tick: 0, actors: [], is_busy: false });
    }
    let bubbles = [];
    for seat in settings.bubble.seats {
        bubbles.push(#{ wanted: (), text: (), state: "closed", tick: 0, is_hushed: false });
    }
    let speakers = [];
    speakers.pad(settings.portraits.len(), ());
    #{
        settings: settings,
        layer: layer,
        portraits: portraits,
        speakers: speakers,
        bubbles: bubbles,
        notice: #{ wanted: (), state: "closed", tick: 0 },
        view: #{ is_wanted: false, place: 0, time: 0, state: "away", tick: 0, actors: [] },
        // What turns behind the player, whoever is there.
        gear: #{ actor: (), state: "away", tick: 0 },
        figures: #{},
        is_aside: false,
        is_talking: false,
        player_name: (),
        // Ticks after which the words go away by themselves, or nothing when they wait for the player.
        reading: (),
        steps: [],
        step: 0,
    }
}

// Whether something still moves before the next step.
fn scene_is_busy() {
    this.is_talking || this.portraits.some(|portrait| portrait.is_busy)
}

fn scene_show(seat, figure) {
    if this.portraits[seat].figure != figure {
        this.speakers[seat] = figure;
        this.portraits[seat].figure = figure;
        this.portraits[seat].is_busy = true;
    }
}

fn scene_hide(seat) {
    this.portraits[seat].figure = ();
    this.portraits[seat].is_busy = this.portraits[seat].shown != ();
}

fn scene_say(seat, text) {
    this.bubbles[seat].wanted = text;
    this.is_talking = true;
}

// Waits until the words of a character are gone.
fn scene_hush(seat) {
    if this.bubbles[seat].state == "closed" {
        return;
    }
    this.bubbles[seat].wanted = ();
    this.bubbles[seat].is_hushed = true;
    this.is_talking = true;
}

fn scene_tell(text) {
    this.notice.wanted = text;
    this.is_talking = true;
}

// Whether the words that have been there for some ticks go away.
fn scene_has_read(screen, ticks) {
    screen.pressed("confirm") || this.reading != () && ticks >= this.reading
}

// The figure of a commander, whom the scenes of the disc call by the position of its speaker.
fn scene_figure_of(commander) {
    if is_numbered(commander) { max(this.settings.speakers.index_of(commander), 0) } else { commander }
}

// Sends away everyone but the player.
fn scene_dismiss() {
    for seat in 1..this.portraits.len() {
        this.portraits[seat].figure = ();
    }
    for seat in 0..this.bubbles.len() {
        this.bubbles[seat].wanted = ();
    }
    this.view.is_wanted = false;
}

fn scene_update(screen) {
    for seat in 0..this.portraits.len() {
        this.scene_update_portrait(screen, seat);
    }
    for seat in 0..this.bubbles.len() {
        this.scene_update_bubble(screen, seat);
    }
    this.scene_update_gear();
    this.scene_update_notice(screen);
    this.scene_update_view();
}

fn scene_update_portrait(screen, seat) {
    let wanted = if seat == 0 && this.is_aside { () } else { this.portraits[seat].figure };
    if this.portraits[seat].state == "away" {
        if wanted == () {
            this.portraits[seat].is_busy = false;
            return;
        }
        this.portraits[seat].shown = wanted;
        this.portraits[seat].slide_start("arriving");
        this.scene_draw_portrait(screen, seat);
    } else if this.portraits[seat].state == "there" && this.portraits[seat].shown != wanted {
        this.portraits[seat].slide_start("leaving");
        this.bubbles[seat].wanted = ();
    }
    let share = this.portraits[seat].slide_step(this.settings.slide);
    let settings = this.settings.portraits[seat];
    if share == () {
        for actor in this.portraits[seat].actors {
            this.layer.remove(actor);
        }
        this.portraits[seat].actors = [];
        this.portraits[seat].shown = ();
        return;
    }
    if this.portraits[seat].state == "there" {
        this.portraits[seat].is_busy = false;
    }
    let places = [settings.place, settings.shadow_place];
    for part in 0..this.portraits[seat].actors.len() {
        this.portraits[seat].actors[part].x = places[part][0] + settings.far * share;
    }
}

// The gear comes with the player for the first time, then only goes away when the player leaves the place to someone.
fn scene_update_gear() {
    let settings = this.settings.gear;
    if this.gear.actor == () {
        if this.portraits[0].shown == () {
            return;
        }
        let layer = this.layer.held(this.settings.portraits[0].hold);
        this.gear.actor = put(layer, this.settings.scene, settings.piece, settings.place);
    }
    if this.gear.state == "away" && !this.is_aside {
        this.gear.slide_start("arriving");
    } else if this.gear.state == "there" && this.is_aside {
        this.gear.slide_start("leaving");
    }
    let share = this.gear.slide_step(this.settings.slide);
    this.gear.actor.visible = share != ();
    this.gear.actor.turn_z += settings.turn;
    if share != () {
        this.gear.actor.x = settings.place[0] + this.settings.portraits[0].far * share;
    }
}

fn scene_draw_portrait(screen, seat) {
    let settings = this.settings.portraits[seat];
    let likeness = this.scene_likeness(screen, settings, this.portraits[seat].shown);
    if likeness == () {
        return;
    }
    let layer = this.layer.held(settings.hold);
    let picture = put_likeness(layer, likeness.picture, settings.place);
    let shadow = put_likeness(layer, likeness.shadow, settings.shadow_place);
    shadow.paint(0.0, 0.0, 0.0);
    shadow.opacity = this.settings.shadow_opacity;
    this.portraits[seat].actors = [picture, shadow];
}

// What shows a character and its shadow, or nothing for someone nobody has drawn.
// A commander that a mod brings gives its picture with its `figure`, or names with its `figures` a scene that has one for
// each side, as those of the disc do. Otherwise it is drawn as the one it is like.
fn scene_likeness(screen, settings, figure) {
    let own = ();
    let figures = ();
    if type_of(figure) == "string" {
        let known = screen.definitions("commanders")[figure];
        let number = screen.look_alike(figure);
        if "figure" in known {
            own = known.figure;
        } else if "figures" in known {
            figures = known.figures;
        } else if number == () {
            return;
        }
        figure = if number == () { this.settings.own_figure } else { this.scene_figure_of(number) };
    }
    let likeness = if "picture" in settings {
        let scene = if figures == () { this.scene_figure_name(figure) } else { figures };
        #{ picture: #{ scene: scene, piece: settings.picture }, shadow: #{ scene: scene, piece: settings.shadow } }
    } else {
        let piece = figure + settings.first_picture;
        #{ picture: #{ scene: this.settings.scene, piece: piece }, shadow: #{ scene: this.settings.scene, piece: piece } }
    };
    if own != () {
        likeness.picture.picture = own;
        likeness.shadow.picture = own;
    }
    likeness
}

// Name of the scene with the pictures of a character.
fn scene_figure_name(figure) {
    let key = figure.to_string();
    let number = if key in this.figures { this.figures[key] } else { figure };
    let digits = number.to_hex();
    if digits.len() < 2 { `figure_0${digits}` } else { `figure_${digits}` }
}

fn scene_update_bubble(screen, seat) {
    let settings = this.settings.bubble;
    switch this.bubbles[seat].state {
        "closed" => {
            if this.bubbles[seat].wanted == () {
                return;
            }
            this.bubbles[seat].text = this.bubbles[seat].wanted;
            this.bubbles[seat].wanted = ();
            this.bubbles[seat].tick = 0;
            this.bubbles[seat].state = "waiting";
            if !settings.seats[seat].is_alone {
                for other in 0..this.bubbles.len() {
                    if !settings.seats[other].is_alone {
                        this.bubbles[other].wanted = ();
                    }
                }
            }
        }
        "waiting" => {
            this.bubbles[seat].tick += 1;
            if this.bubbles[seat].tick < settings.wait && !settings.seats[seat].is_alone {
                return;
            }
            this.scene_open_bubble(screen, seat);
        }
        "opening" => {
            this.bubbles[seat].tick += 1;
            this.scene_shape_bubble(seat, this.bubbles[seat].tick);
            if this.bubbles[seat].tick >= settings.opening {
                this.bubbles[seat].state = "writing";
                this.bubbles[seat].tick = 0;
                this.bubbles[seat].words.shown = 0;
                this.bubbles[seat].words.visible = true;
            }
        }
        "writing" => {
            this.bubbles[seat].tick += 1;
            if screen.pressed("confirm") {
                this.bubbles[seat].words.show_all();
            } else if this.bubbles[seat].tick % settings.letter == 1 {
                this.bubbles[seat].words.shown += 1;
            }
            if this.bubbles[seat].words.is_complete {
                this.bubbles[seat].state = "written";
                this.bubbles[seat].tick = 0;
            }
        }
        "written" => {
            this.bubbles[seat].tick += 1;
            if this.bubbles[seat].tick > settings.rest && this.scene_has_read(screen, this.bubbles[seat].tick) {
                this.is_talking = false;
                this.scene_close_bubble(seat);
            }
        }
        "closing" => {
            this.bubbles[seat].tick -= 1;
            if this.bubbles[seat].tick > 0 {
                this.scene_shape_bubble(seat, this.bubbles[seat].tick);
                return;
            }
            for part in this.bubbles[seat].parts {
                this.layer.remove(part);
            }
            this.bubbles[seat].state = "closed";
            this.bubbles[seat].text = ();
            if this.bubbles[seat].is_hushed {
                this.bubbles[seat].is_hushed = false;
                this.is_talking = false;
            }
        }
    }
}

fn scene_open_bubble(screen, seat) {
    let settings = this.settings.bubble;
    let place = settings.seats[seat];
    let layer = this.layer.held(place.hold);
    let words = this.scene_words(screen, layer, this.bubbles[seat].text);
    words.visible = false;
    words.colour = place.colour;
    words.advance = settings.advance;
    let kind = settings.kinds[min(max(words.lines, settings.fewest_lines) - settings.fewest_lines, settings.kinds.len() - 1)];
    let width = words.width;
    let missing = max(settings.fewest_columns - width, 0.0);
    let written = kind.texts[seat];
    words.x = written[0] + missing * settings.advance / 2;
    if place.look > 0 {
        words.x += if missing > 0.0 {
            settings.right.few
        } else {
            max(settings.right.columns - width, 0.0) * settings.right.step
        };
    }
    words.y = -written[1];

    let bubble = layer.actor(this.settings.scene, kind.piece);
    let stand = kind.places[seat];
    bubble.place(stand[0], stand[1], settings.depth);
    bubble.turn_x = stand[2];
    bubble.turn_y = stand[3];
    bubble.look = place.look;
    let parts = [bubble, words];
    if this.player_name != () && "speaker" in place {
        parts.push(this.scene_add_label(seat, kind, place));
        parts.push(this.scene_write_speaker(screen, seat, kind, place));
    }
    this.bubbles[seat].bubble = bubble;
    this.bubbles[seat].words = words;
    this.bubbles[seat].parts = parts;
    this.bubbles[seat].width = max(width, settings.fewest_columns);
    this.bubbles[seat].state = "opening";
    this.bubbles[seat].tick = 0;
    this.scene_shape_bubble(seat, 0);
}

// What is said: a text of the disc has a number, and what a mod writes is a text in several languages.
// The last line of the texts of the disc is ended too, which counts as one more line.
fn scene_words(screen, layer, text) {
    let messages = this.settings.messages;
    if type_of(text) == "map" {
        layer.write(messages, screen.translate(text) + "\n")
    } else {
        layer.text(messages, 0, text)
    }
}

// The strip behind the name of who talks.
fn scene_add_label(seat, kind, place) {
    let label = this.settings.label;
    let actor = this.layer.held(place.hold).actor(this.settings.scene, label.piece);
    actor.place(kind.labels[seat][0], kind.labels[seat][1], label.depth);
    actor.look = place.look;
    actor
}

// Writes who speaks in the middle of the strip.
fn scene_write_speaker(screen, seat, kind, place) {
    let label = this.settings.label;
    let name = if seat == 0 {
        this.player_name
    } else {
        this.scene_speaker_name(screen, seat)
    };
    let text = this.layer.held(place.hold).write(this.settings.messages, name);
    text.size = label.size;
    text.advance = label.advance;
    text.colour = place.speaker;
    text.x = kind.names[seat][0] + (label.columns - text.width) * label.advance / 2.0;
    text.y = -kind.names[seat][1];
    text
}

// Whoever is nobody known takes the name of the first figure.
fn scene_speaker_name(screen, seat) {
    let figure = this.speakers[seat];
    if type_of(figure) == "string" {
        return screen.translate(screen.definitions("commanders")[figure].name);
    }
    if figure == () || figure >= this.settings.speakers.len() {
        figure = 0;
    }
    let commander = this.settings.speakers[figure];
    let id = commander.to_string();
    let id = if id.len() < 2 { `commander_0${id}` } else { `commander_${id}` };
    screen.translate(screen.definitions("commanders")[id].name)
}

fn scene_shape_bubble(seat, tick) {
    let share = tick.to_float() / this.settings.bubble.opening;
    let bubble = this.bubbles[seat].bubble;
    bubble.shape = this.bubbles[seat].width * sin(share * PI() / 2.0);
    for part in this.bubbles[seat].parts {
        part.opacity = share;
    }
}

fn scene_close_bubble(seat) {
    this.bubbles[seat].state = "closing";
    this.bubbles[seat].tick = this.settings.bubble.opening;
    this.bubbles[seat].words.visible = false;
}

fn scene_update_notice(screen) {
    let settings = this.settings.notice;
    switch this.notice.state {
        "closed" => {
            if this.notice.wanted == () {
                return;
            }
            this.notice.state = "waiting";
            this.notice.tick = if this.bubbles.some(|bubble| bubble.wanted != ()) { settings.wait } else { 0 };
            for seat in 0..this.bubbles.len() {
                this.bubbles[seat].wanted = ();
            }
        }
        "waiting" => {
            this.notice.tick -= 1;
            if this.notice.tick > 0 {
                return;
            }
            this.scene_open_notice(screen);
            screen.sound(settings.sound);
            this.notice.slide_start("arriving");
        }
        "there" => {
            this.notice.tick += 1;
            if this.scene_has_read(screen, this.notice.tick) {
                this.notice.words.visible = false;
                this.notice.slide_start("leaving");
            }
        }
    }
    if this.notice.state == "waiting" {
        return;
    }
    let share = this.notice.slide_step(this.settings.slide);
    if share == () {
        for part in this.notice.parts {
            this.layer.remove(part);
        }
        this.layer.remove(this.notice.words);
        this.notice = #{ wanted: (), state: "closed", tick: 0 };
        this.is_talking = false;
        return;
    }
    if this.notice.state == "there" {
        this.notice.words.visible = true;
    }
    // It goes from the right side of the picture to the left one.
    let side = if this.notice.state == "leaving" { -share } else { share };
    for part in 0..this.notice.parts.len() {
        this.notice.parts[part].x = this.notice.board.parts[part].place[0] + settings.far * side;
        this.notice.parts[part].hold = [side, 0.0];
        this.notice.parts[part].turn_z += this.notice.board.parts[part].turn;
    }
}

fn scene_open_notice(screen) {
    let settings = this.settings.notice;
    let words = this.scene_words(screen, this.layer, this.notice.wanted);
    let lines = words.lines;
    let board = settings.boards.find(|board| lines <= board.lines) ?? settings.boards[-1];
    this.notice.board = board;
    this.notice.parts = [];
    for part in board.parts {
        let actor = this.layer.actor(this.settings.scene, part.piece);
        actor.place(part.place[0], part.place[1], part.place[2]);
        actor.size = part.size;
        actor.turn_z = part.start;
        this.notice.parts.push(actor);
    }
    words.visible = false;
    words.size = settings.size;
    words.advance = settings.advance;
    words.colour = settings.colour;
    words.x = (settings.width - settings.advance * words.width) / 2;
    words.y = board.y;
    this.notice.words = words;
}

// Shows the picture of a place under the characters.
fn scene_view_place(place, time) {
    this.view.is_wanted = true;
    this.view.place = place;
    this.view.time = time;
}

// The picture of the place is gone at once.
fn scene_clear_view() {
    for part in this.view.actors {
        this.layer.remove(part.actor);
    }
    this.view.actors = [];
    this.view.is_wanted = false;
    this.view.state = "away";
}

fn scene_update_view() {
    let settings = this.settings.view;
    if this.view.state == "away" && this.view.is_wanted {
        this.view.actors = [];
        let pieces = settings.parts;
        for part in pieces {
            let piece = if part.piece < 0 { settings.places[this.view.place] } else { part.piece };
            let actor = this.layer.held(settings.hold).actor(this.settings.scene, piece);
            let height = if "is_cloud" in part && settings.places[this.view.place] == settings.high { settings.rise } else { 0.0 };
            actor.place(part.place[0], part.place[1] + height, part.place[2]);
            if part.is_timed {
                actor.look = this.view.time;
            }
            if "opacity" in part {
                actor.opacity = part.opacity;
            }
            if part.is_shadow {
                actor.paint(0.0, 0.0, 0.0);
            }
            this.view.actors.push(#{ actor: actor, drift: 0.0, fade: 0 });
        }
        this.view.slide_start("arriving");
    } else if this.view.state == "there" && !this.view.is_wanted {
        this.view.slide_start("leaving");
    }
    let share = this.view.slide_step(this.settings.slide);
    if share == () {
        for part in this.view.actors {
            this.layer.remove(part.actor);
        }
        this.view.actors = [];
        return;
    }
    for part in 0..this.view.actors.len() {
        this.scene_move_view_part(part, settings.far * share);
    }
}

// Clouds go left, vanish and come back on the right, as long as the picture stays in its place.
fn scene_move_view_part(part, offset) {
    let settings = this.settings.view;
    let place = settings.parts[part].place;
    if "is_cloud" in settings.parts[part] && this.view.state == "there" {
        this.view.actors[part].drift -= settings.wind;
        let x = place[0] + this.view.actors[part].drift;
        if x < 0.0 {
            this.view.actors[part].fade += 1;
            let left = 1.0 - this.view.actors[part].fade.to_float() / settings.fade;
            this.view.actors[part].actor.opacity = settings.parts[part].opacity * left;
            if this.view.actors[part].fade >= settings.fade {
                this.view.actors[part].fade = 0;
                this.view.actors[part].drift += settings.turn_back;
                this.view.actors[part].actor.opacity = settings.parts[part].opacity;
            }
        }
    }
    this.view.actors[part].actor.x = place[0] + this.view.actors[part].drift + offset;
}
