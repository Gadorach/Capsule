// The arguments have the `what` that is played: a `music`, a `jingle`, a `sound` or a `voice`, its `name`, and the `clip` of
// a voice.

fn start(screen) {
    let asked = screen.arguments;
    switch asked.what {
        "music" => screen.music(asked.name),
        "jingle" => screen.jingle(asked.name),
        "sound" => screen.sound(asked.name),
        "voice" => screen.voice(asked.name, asked.clip),
        _ => throw `nothing plays a ${asked.what}`,
    }
    this.tick = 0;
}

fn update(screen) {
    let limits = screen.values.limits;
    let what = screen.arguments.what;
    this.tick += 1;
    if what in limits && this.tick > limits[what] {
        screen.quit();
    }
}
