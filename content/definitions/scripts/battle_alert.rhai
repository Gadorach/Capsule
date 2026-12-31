// The sign of a weapon that has nothing left to shoot when the player uses it.
// In the functions that change it, `this` is the signs.

fn new_battle_alert(settings, layer) {
    let signs = [];
    for ammunition in settings.signs.keys() {
        let place = settings.places[ammunition];
        let shifted = [place[0] + settings.sign_shift, place[1], place[2]];
        signs.push(#{
            ammunition: ammunition,
            parts: [
                gauge_put(layer, settings.scene, settings.frame, place),
                gauge_put(layer, settings.scene, settings.signs[ammunition], shifted),
            ],
            // Ticks since it has appeared, or nothing.
            tick: (),
        });
    }
    #{ settings: settings, signs: signs }
}

// `emptied` has the weapons that somebody has just used without anything left to shoot.
fn alert_update(screen, unit, emptied) {
    for event in emptied {
        if event.unit == unit {
            for position in 0..this.signs.len() {
                if this.signs[position].ammunition == event.ammunition && this.signs[position].tick == () {
                    this.signs[position].tick = 0;
                    screen.say(unit, "no_ammunition");
                }
            }
        }
    }
    for position in 0..this.signs.len() {
        this.signs[position].alert_blink(this.settings);
    }
}

fn alert_blink(settings) {
    if this.tick != () {
        this.tick = if this.tick < settings.ticks { this.tick + 1 };
    }
    for part in this.parts {
        part.visible = this.tick != ();
        part.look = if this.tick == () || this.tick / settings.blink % 2 == 1 { 0 } else { 1 };
    }
}
