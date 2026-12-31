// The faces of those who lead the borgs and speak in the battle.
// In the functions that change it, `this` is the faces, or one of them.

fn new_battle_faces(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        faces: [],
        // Number of the last speech whose face has come.
        last: 0,
    }
}

// Makes someone speak as the plan of the battle asks.
fn face_speak(screen, speaker, event) {
    if event.shows_face {
        screen.voice_with_face(speaker, event.text);
    } else {
        screen.voice(speaker, event.text);
    }
}

fn faces_update(screen) {
    let voices = screen.voices;
    for voice in voices {
        if voice.number > this.last {
            this.last = voice.number;
            this.faces_welcome(screen, voice);
        }
    }
    let kept = [];
    for face in this.faces {
        if face.face_follow(screen, this.settings, voices) {
            kept.push(face);
        } else {
            this.layer.remove(face.actor);
        }
    }
    this.faces = kept;
}

// Shows a face when the one who speaks leads a borg of the battle.
fn faces_welcome(screen, voice) {
    let shown = if voice.shows_face { face_of(screen, this.settings.scenes, voice.speaker) };
    if shown == () {
        return;
    }
    let unit = voice.unit;
    if unit == () {
        unit = face_unit(screen, voice.speaker);
        if unit == () {
            return;
        }
    }
    let place = this.settings.place;
    let actor = put_likeness(this.layer, shown, [place[0], place[1] + this.settings.step * voice.channel, place[2]]);
    actor.width = this.settings.size;
    actor.height = 0.0;
    actor.play(0);
    actor.speed = 0.0;
    this.faces.push(#{
        number: voice.number,
        channel: voice.channel,
        unit: unit,
        leader: screen.battle.units[unit].commander,
        actor: actor,
        height: 0.0,
        ticks: 0,
    });
}

// Where the face of a speaker is, if there is one.
// A commander that a mod brings tells it with its `speaking`, or has the one it is like.
fn face_of(screen, scenes, speaker) {
    let number = speaker;
    if !is_numbered(speaker) {
        let commanders = screen.definitions("commanders");
        if !commanders.contains(speaker) {
            return;
        }
        if "speaking" in commanders[speaker] {
            return commanders[speaker].speaking;
        }
        number = screen.look_alike(speaker);
    }
    if number != () && number < scenes.len() {
        #{ scene: scenes[number], piece: 0 }
    }
}

// The first unit someone leads.
fn face_unit(screen, speaker) {
    for position in 0..screen.battle.units.len() {
        if face_number(screen, screen.battle.units[position]) == speaker {
            return position;
        }
    }
}

// Number of the one who leads a unit, the player having no commander.
fn face_number(screen, unit) {
    if unit.commander != () {
        commander_name(screen, unit.commander)
    } else if unit.is_player {
        0
    }
}

// Grows while the voice is heard, then goes away. Tells whether the face is still there.
fn face_follow(screen, settings, voices) {
    let own = ();
    for voice in voices {
        if voice.number == this.number {
            own = voice;
        } else if voice.channel == this.channel {
            return false;
        }
    }
    if screen.battle.is_over || screen.battle.units[this.unit].commander != this.leader {
        return false;
    }
    if own == () {
        this.height -= settings.growth;
        this.actor.frame = 0;
    } else {
        this.height = min(this.height + settings.growth, settings.size);
        // A mouth nobody has drawn the movements of opens and closes.
        this.actor.frame = if own.mouth != () { own.mouth } else { this.ticks / settings.beat % 2 };
        this.ticks += 1;
    }
    this.actor.height = max(this.height, 0.0);
    this.height > 0.0
}
