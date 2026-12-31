// Teaches something to the player, a panel after the other, while everything else stands still.
// In the functions that change it, `this` is the lesson.

// `steps` says what is told and heard.
fn new_lesson(screen, steps) {
    let settings = screen.definitions("tables").lesson;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.sorted = true;
    #{
        settings: settings,
        layer: layer,
        steps: steps,
        step: 0,
        state: "following",
        tick: 0,
        // Whether everything else stands still.
        stops: false,
        panel: (),
        words: (),
        speaker: (),
        width: 0.0,
    }
}

// Goes on by a tick, and tells whether the lesson is over.
fn lesson_update(screen) {
    let settings = this.settings;
    switch this.state {
        "following" => return this.lesson_follow(screen),
        "waiting" => {
            this.tick -= 1;
            if this.tick <= 0 {
                this.state = "following";
            }
        }
        "opening" => {
            this.tick += 1;
            this.lesson_shape(settings);
            if this.tick >= settings.opening {
                this.lesson_becomes("writing", 0);
                this.words.visible = true;
            }
        }
        "writing" => if screen.pressed("confirm") || this.words.is_complete {
            this.words.show_all();
            this.lesson_speak(settings, settings.speaker.still);
            this.lesson_becomes("resting", settings.rest);
        } else {
            this.tick += 1;
            if this.tick >= settings.letter {
                this.tick = 0;
                this.words.shown += 1;
                this.lesson_speak(settings, screen.random(settings.speaker.looks));
            }
        },
        "resting" => {
            this.tick -= 1;
            if this.tick <= 0 {
                this.state = "written";
            }
        }
        "written" => if screen.pressed("confirm") {
            this.words.visible = false;
            this.speaker.visible = false;
            this.lesson_becomes("closing", settings.opening);
        },
        "closing" => {
            this.tick -= 1;
            this.lesson_shape(settings);
            if this.tick <= 0 {
                this.lesson_clear();
                this.state = "following";
            }
        }
    }
    false
}

fn lesson_becomes(state, tick) {
    this.state = state;
    this.tick = tick;
}

// Does the next step, and tells whether it was the last one.
fn lesson_follow(screen) {
    let step = this.steps[this.step];
    this.step += 1;
    switch step.act {
        "wait" => this.lesson_becomes("waiting", step.ticks),
        "voice" => {
            screen.voice(step.speaker, step.clip);
        }
        "say" => {
            this.stops = true;
            this.lesson_open(step.text);
        }
        "end" => this.stops = false,
        _ => throw `the step ${step.act} of the lesson is unknown`,
    }
    step.act == "end"
}

fn lesson_open(text) {
    let settings = this.settings;
    let words = this.layer.text(settings.messages, 0, text);
    let columns = settings.columns;
    let kind = max(words.lines - settings.fewest_lines, 0);
    let kind = settings.panels[min(kind, settings.panels.len() - 1)];
    words.visible = false;
    words.shown = 0;
    words.advance = settings.advance;
    words.x = settings.middle - min(words.width, columns.most) * settings.advance / 2;
    words.y = -kind.top;
    this.width = max(min(words.width, columns.most), columns.fewest).to_float();
    this.words = words;
    this.panel = put(this.layer, settings.scene, kind.piece, settings.place);
    let speaker = settings.speaker;
    this.speaker = put(this.layer, settings.scene, speaker.piece, speaker.place);
    this.speaker.x += speaker.step * (this.width - columns.fewest);
    this.speaker.visible = false;
    this.lesson_becomes("opening", 0);
    this.lesson_shape(settings);
}

fn lesson_shape(settings) {
    let share = this.tick.to_float() / settings.opening;
    this.panel.shape = this.width * sin(share * PI() / 2.0);
    this.panel.opacity = settings.opacity * share;
}

// Shows who speaks, with another look.
fn lesson_speak(settings, look) {
    this.speaker.visible = true;
    this.speaker.play(0);
    this.speaker.speed = 0.0;
    this.speaker.frame = look;
}

fn lesson_clear() {
    for part in [this.panel, this.words, this.speaker] {
        this.layer.remove(part);
    }
}
