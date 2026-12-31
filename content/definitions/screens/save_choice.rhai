// The player chooses the save to play with, or a new one.

fn start(screen) {
    let values = screen.values;
    this.boxes = save_boxes(screen, values.most);
    this.phase = "arriving";
    this.next = ();
    // Without any campaign there is nothing to choose, and the colour the title left stays until the story comes.
    if this.boxes.len() < 2 {
        this.phase = "skipping";
        screen.veil(values.arriving_colour, 1.0);
        return;
    }
    let settings = screen.definitions("tables").versus_panel;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(values.scene);
    layer.has_haze = false;
    layer.sorted = true;
    let back = put_plain(layer.fitted("stretched"), values.scene, settings.back.piece, [0.0, 0.0, settings.back.depth]);
    back.look = values.back.look;
    back.size = values.back.size;
    this.beat = settings.words.beat;
    this.fading = settings.fading;
    let place = settings.words.words.find(|word| word.doing == "file").place;
    this.words = new_menu_word(layer.held(settings.words.hold), values.scene, values.words, place, 0);
    this.arrows = put_plain(layer.opened(settings.arrows.seam), values.scene, settings.arrows.piece, settings.arrows.place);
    this.arrow_ticks = settings.arrows.ticks;
    let hints = values.hints;
    let rows = screen.definitions("tables").versus_hints.rows;
    this.hints = [];
    for (row, index) in hints.rows {
        let hint = rows[row];
        hint.place[0] = hints.places[index];
        this.hints.push(new_menu_hint(layer, values.scene, hint, hints));
    }
    let quarter = #{ layer: layer, scene: values.scene, texts: "messages", files: this.boxes };
    this.panel = new_file_panel(quarter, settings.file);
    let playthrough = values.playthrough;
    this.playthrough = this.panel.moving.parts_add(layer.write("messages", ""), playthrough.place);
    this.playthrough.stance = "upright";
    this.playthrough.size = playthrough.size;
    this.playthrough.advance = playthrough.advance;
    this.playthrough.colour = playthrough.colour;
    this.shown = ();
    this.tick = 0;
    let chosen = this.boxes.index_of(|box| box.number == screen.save_number);
    this.choice = #{
        file: max(chosen, 0),
        way: 1,
        there: #{ file: true },
        accepted: #{ file: false },
    };
    screen.fade_in(values.arriving_colour, values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    if this.phase == "skipping" {
        this.open_story(screen, values);
        return;
    }
    this.tick += 1;
    switch this.phase {
        "arriving" => if !screen.is_fading {
            this.phase = "choosing";
        },
        "choosing" => this.choose(screen, values),
        "chosen" => {
            this.wait -= 1;
            if this.wait <= 0 {
                this.leave(screen, values, values.story);
            }
        }
        "leaving" => if !screen.is_fading {
            if this.next == values.story {
                this.open_story(screen, values);
            } else {
                screen.open(this.next, #{ skips_logos: true });
            }
            return;
        },
    }
    this.draw_boxes(screen, values);
}

fn choose(screen, values) {
    let way = if screen.repeated("right") { 1 } else if screen.repeated("left") { -1 } else { 0 };
    if screen.pressed("confirm") || screen.pressed("start") {
        screen.sound(values.sounds.accept);
        this.take_save(screen, this.boxes[this.choice.file].number);
        this.choice.there.file = false;
        this.choice.accepted.file = true;
        this.wait = values.leaving;
        this.phase = "chosen";
    } else if screen.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.leave(screen, values, values.title);
    } else if way != 0 {
        let count = this.boxes.len();
        this.choice.file = (this.choice.file + way + count) % count;
        this.choice.way = way;
        screen.sound(values.sounds.move);
    }
}

// The options stay those the player has set, whatever the save is.
fn take_save(screen, number) {
    let options = screen.saved("options");
    screen.choose_save(number);
    if options != () {
        screen.keep("options", options);
        screen.save();
    }
}

// The story arrives out of the same colour as this screen, and the title out of the dark.
fn leave(screen, values, next) {
    this.next = next;
    this.phase = "leaving";
    screen.fade_out(if next == values.story { values.arriving_colour } else { [0.0, 0.0, 0.0] }, values.fade);
    screen.silence(values.fade);
}

fn open_story(screen, values) {
    screen.open(values.story, screen.arguments);
}

fn draw_boxes(screen, values) {
    let is_active = this.phase == "choosing";
    this.panel.file_draw(this.choice);
    if this.panel.file != this.shown {
        this.shown = this.panel.file;
        this.show_playthrough(screen, values.playthrough, this.boxes[this.shown].playthrough);
    }
    this.words.word_draw(this.choice.there.file, this.beat, this.fading);
    let ticks = if is_active { this.arrow_ticks.active } else { this.arrow_ticks.accepted };
    this.arrows.visible = this.phase in ["choosing", "chosen"] && this.tick / ticks % 2 == 0;
    let is_second = this.tick / values.hints.ticks % 2 == 1;
    for index in 0..this.hints.len() {
        this.hints[index].hint_draw(#{ choosing: is_active }, values.hints, is_second);
    }
}

// Tells which campaign of the save is under way, in the middle.
fn show_playthrough(screen, settings, number) {
    let text = "";
    if number != () {
        text = interface_text(screen, "playthrough");
        text.replace("{number}", number.to_string());
    }
    this.playthrough.write(text);
    // The place of a text is the middle of its first letter.
    let last = this.panel.moving.parts.len() - 1;
    this.panel.moving.parts[last].offset[0] = settings.place[0] + settings.advance * (1.0 - this.playthrough.width) / 2.0;
}
