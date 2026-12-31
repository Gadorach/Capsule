// What the team of a player has gathered to burst.
// In the functions that change it, `this` is the gauge.

fn new_battle_burst(settings, layer) {
    let place = settings.place;
    #{
        settings: settings,
        wheel: gauge_put(layer, settings.scene, settings.wheel, place),
        fill: gauge_put(layer, settings.scene, settings.fill.piece, [place[0], place[1], place[2] + settings.fill.rise]),
        gathered: (),
        is_full: false,
        // Ticks the wheel still turns.
        turning: 0,
        glow: 0.0,
    }
}

fn burst_update(screen, team) {
    let settings = this.settings;
    let gathered = team.burst.gathered.to_int();
    if this.gathered == () {
        this.gathered = gathered;
    }
    if this.gathered != gathered {
        this.gathered = gathered;
        this.turning = settings.ticks;
    }
    let is_full = team.burst.full > 0.0 && team.burst.gathered >= team.burst.full;
    if is_full && !this.is_full {
        screen.sound(settings.sound);
    }
    this.is_full = is_full;
    let turn = 0.0;
    if is_full {
        this.turning = 0;
        turn = -settings.turn;
        this.glow = (this.glow + settings.glow.step) % settings.glow.length;
    } else if this.turning > 0 {
        this.turning -= 1;
        turn = settings.turn;
    }
    this.wheel.turn_z += turn;
    this.fill.look = if is_full {
        settings.glow.first + this.glow
    } else if team.burst.full > 0.0 {
        settings.fill.last * gathered / team.burst.full
    } else {
        0.0
    };
}
