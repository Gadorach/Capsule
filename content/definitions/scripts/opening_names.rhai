// The names of the forces of the players, with the lights that shine behind them.
// In these functions, `this` is the opening.

fn show_name(screen, layer, fighter) {
    let settings = this.settings.name;
    let fighters = this.settings.fighters;
    let lights = [];
    for number in 0..2 {
        let light = layer.actor(this.settings.scene, settings.piece);
        light.look = screen.random(settings.looks);
        lights.push(light);
    }
    let words = screen.layer().write(this.settings.messages, fighter.name.words);
    words.hold = lights[0].hold;
    words.colour = settings.colours[fighter.name.team];
    fit_name(words, settings, settings.room);
    this.names.push(#{
        lights: lights,
        shifts: [[0.0, 0.0], [0.0, 0.0]],
        words: words,
        shift: if fighter.name.team == 0 { settings.start } else { settings.end - words.advance * words.width },
        layer: layer,
        place: fighter.name.place,
        far: -fighters.disks.far * fighter.side,
        ticks: fighters.ticks,
        wait: screen.random(settings.waits[0]) * settings.waits[1],
    });
}

// Two lights shine one after the other behind the name.
fn move_names(screen, settings) {
    let draws = settings.draws;
    for name in this.names {
        let left = 1.0 - min(this.tick.to_float() / name.ticks, 1.0);
        let shining = max(this.tick - name.ticks - name.wait, 0) % settings.ticks;
        let share = (1.0 + cos((360.0 * shining / settings.ticks).to_radians())) / 2.0;
        for number in 0..2 {
            let light = name.lights[number];
            if this.tick > name.ticks + name.wait && shining == number * settings.ticks / 2 {
                let hidden = 1 - number;
                name.lights[hidden].look = screen.random(settings.looks);
                name.shifts[hidden] = settings.shakes.map(|width| width * ((screen.random(draws) + 1.0) / draws - 0.5));
            }
            let brightness = if number == 0 { share } else { 1.0 - share };
            light.paint(brightness, brightness, brightness);
            light.place(name.place[0] + name.far * left + name.shifts[number][0], name.place[1] + name.shifts[number][1], settings.depth);
        }
        let seen = name.layer.project(name.lights[0]);
        name.words.x = seen.x + name.shift;
        name.words.y = seen.y + settings.height;
    }
}
