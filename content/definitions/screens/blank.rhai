// A screen made of its contents alone: what can be chosen there and where it leads, its music and the way back.

fn start(screen) {
    let values = screen.values;
    this.menu = new_contents_menu(values.menu);
    this.music = ();
    // Where the player goes once everything is dark.
    this.goal = ();
    this.hear(screen);
    screen.fade_in(values.veil, values.fade);
}

fn update(screen) {
    let values = screen.values;
    let choices = contents_choices(screen);
    if this.goal != () {
        if !screen.is_fading {
            this.go_on(screen, values);
        }
    } else {
        this.hear(screen);
        this.choose(screen, choices, values.sounds);
    }
    this.menu.contents_show(screen, choices);
}

// Plays the music of the contents, from its beginning when it is another one.
fn hear(screen) {
    let contents = screen.contents;
    let music = if "music" in contents { contents.music } else { () };
    if music != () && music != this.music {
        screen.music(music);
    }
    this.music = music;
}

fn choose(screen, choices, sounds) {
    if this.menu.contents_move(screen, choices) {
        screen.sound(sounds.move);
    }
    let contents = screen.contents;
    let chosen = contents_choice(choices, this.menu.chosen);
    if chosen != () && accepts(screen) {
        screen.sound(sounds.accept);
        this.leave(screen, chosen.goal);
    } else if "back" in contents && screen.pressed("cancel") {
        screen.sound(sounds.cancel);
        this.leave(screen, contents.back);
    }
}

fn leave(screen, goal) {
    this.goal = goal;
    screen.fade_out(screen.values.veil, screen.values.fade);
    if goal != "close" && !(type_of(goal) == "map" && "visit" in goal) {
        screen.silence(screen.values.fade);
    }
}

// What comes over this screen gives way to it once it closes.
fn go_on(screen, values) {
    let goal = this.goal;
    this.goal = ();
    this.menu.contents_go(screen, goal);
    // What came over this screen can have changed the music.
    this.music = ();
    screen.fade_in(values.veil, values.fade);
}
