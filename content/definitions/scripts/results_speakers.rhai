// The commanders who say what they think of the battle: the one of the player, then those of the other side.
// In the functions that change it, `this` is the speakers.

// `about` has the numbers of the commanders of the player, `ours`, then those of the others, `theirs`.
fn new_results_speakers(screen, settings, layer, about, is_won) {
    let speakers = #{
        settings: settings,
        layer: layer,
        about: about,
        is_won: is_won,
        tick: 0,
        leader: (),
        rest: if is_won { settings.rests.joy } else { settings.rests.sorrow },
        others: [],
        is_leaving: false,
        // Commanders who have not spoken yet.
        waiting: about.ours,
    };
    let picture = if is_won { settings.pictures.joy } else { settings.pictures.sorrow };
    speakers.leader = layer.held(settings.holds.ours).actor(speakers_picture(picture, about.ours[min(1, about.ours.len() - 1)]), 0);
    speakers.leader.play(0);
    speakers.speakers_say(screen);
    speakers
}

fn speakers_picture(name, commander) {
    let digits = commander.to_hex();
    if digits.len() < 2 { `${name}0${digits}` } else { `${name}${digits}` }
}

// Each one says something in turn, once nobody speaks.
fn speakers_say(screen) {
    if this.waiting.len() == 0 || screen.voices.len() > 0 {
        return;
    }
    let speaker = this.waiting.shift();
    let occasion = this.settings.occasions[if this.is_won { "won" } else { "lost" }];
    let voices = screen.definitions("voices");
    for id in voices.ids {
        let voice = voices[id];
        // Someone that a mod brings is known by the identifier of the voice.
        let number = if "number" in voice { voice.number } else { id };
        if number == speaker && "lines" in voice && occasion in voice.lines[0] {
            let lines = voice.lines[0][occasion];
            screen.voice(speaker, lines[screen.random(lines.len())]);
            return;
        }
    }
}

// Lets the other side answer, and tells whether somebody does.
fn speakers_answer(screen) {
    let theirs = this.about.theirs;
    if theirs.len() == 0 {
        return false;
    }
    let settings = this.settings;
    let picture = if this.is_won { settings.pictures.dismay } else { settings.pictures.calm };
    let layer = this.layer.held(settings.holds.theirs);
    for position in 0..theirs.len() {
        let seat = settings.places[position];
        let scene = speakers_picture(picture, theirs[position]);
        let shadow = layer.actor(scene, 0);
        shadow.paint(0.0, 0.0, 0.0);
        shadow.opacity = settings.shadow.opacity;
        let actor = layer.actor(scene, 0);
        let shift = settings.shadow.shift;
        let place = seat.place;
        actor.place(place[0], place[1], place[2]);
        shadow.place(place[0] + shift[0], place[1] + shift[1], place[2] + shift[2]);
        for part in [actor, shadow] {
            part.width = seat.size;
            part.height = seat.size;
        }
        this.others.push(#{ actors: [actor, shadow], places: [place[0], place[0] + shift[0]], far: settings.far, tick: 0 });
    }
    this.waiting = theirs;
    true
}

fn speakers_update(screen) {
    let settings = this.settings;
    this.tick += 1;
    this.speakers_say(screen);
    let is_waiting = this.leader.frame >= this.rest && !this.is_leaving;
    this.leader.speed = if is_waiting { 0.0 } else { 1.0 };
    for position in 0..this.others.len() {
        this.others[position].tick += 1;
        let tick = this.others[position].tick;
        if this.is_leaving {
            this.others[position].far += settings.leaving;
        } else if tick <= settings.arriving.ticks {
            this.others[position].far += settings.arriving.pace;
        } else if tick <= settings.arriving.ticks + settings.returning.ticks {
            this.others[position].far += settings.returning.pace;
        }
        let other = this.others[position];
        for part in 0..other.actors.len() {
            other.actors[part].x = other.places[part] + other.far;
            other.actors[part].visible = other.far <= settings.far;
        }
    }
}
