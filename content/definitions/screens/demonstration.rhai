// A battle that the machines fight while a camera goes from one to the other.

fn start(screen) {
    let values = screen.values;
    let logo = values.logo;
    this.logo = screen.layer().held(logo.hold).picture(logo.picture, logo.area);
    this.logo.place(logo.place[0], logo.place[1], logo.place[2]);
    this.logo.width = logo.size[0] / logo.area[2];
    this.logo.height = logo.size[1] / logo.area[3];
    // The time taken to show who fights counts.
    this.tick = screen.arguments.opening_ticks;
    this.is_leaving = false;
    screen.battle_shot = "roving";
    screen.runs_battle = true;
    screen.plays_battle = false;
    screen.fade_in([0.0, 0.0, 0.0], values.appear);
    screen.sound(values.sounds.start);
    screen.music(versus_music(screen));
}

fn update(screen) {
    let values = screen.values;
    if screen.pressed("start") {
        screen.open(values.title);
        return;
    }
    // Everyone fights as soon as the last one has come.
    if !screen.battle.expects_units {
        screen.plays_battle = true;
    }
    if this.is_leaving {
        if !screen.is_fading {
            screen.open(values.next, #{ skips_logos: true });
        }
        return;
    }
    this.tick += 1;
    if this.tick >= values.length {
        this.is_leaving = true;
        screen.end_sounds();
        screen.hears_battle = false;
        screen.fade_out([0.0, 0.0, 0.0], values.fade);
        screen.silence(values.fade);
    }
}
