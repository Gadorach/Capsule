// The number of the player of a view, and what follows it: the sign of the last borg, then the word of the defeat.
// In the functions that change it, `this` is the plate.

// The word of the defeat has a layer of its own.
fn new_battle_plate(settings, layer, defeat_layer) {
    #{
        settings: settings,
        layer: layer,
        defeat_layer: defeat_layer,
        plate: (),
        state: "well",
        tick: 0,
        // The sign of the last borg, then the word of the defeat.
        sign: (),
    }
}

fn plate_update(screen, place, seat) {
    let settings = this.settings;
    if this.plate == () {
        this.plate_put(place, seat);
    }
    if !seat.is_player {
        return;
    }
    let unit = screen.battle.units[seat.unit];
    if this.state in ["well", "last"] && unit.is_out {
        this.plate_show_defeat();
    }
    this.tick += 1;
    switch this.state {
        "well" => {
            let energy = screen.battle.teams[unit.team];
            if "last" in settings && unit.is_there && energy.has_energy && energy.energy <= unit.cost {
                this.plate_show_last();
            }
        }
        "last" => {
            let size = min(this.tick.to_float() / settings.last.growth, 1.0);
            this.sign.width = size;
            this.sign.height = size;
            this.sign.look = max(this.tick - settings.last.growth, 0) / settings.last.blink % 2;
        }
        "out" => {
            let left = 1.0 - (this.tick - settings.defeat.ticks).to_float() / settings.defeat.fade;
            this.sign.opacity = min(max(settings.defeat.slope * left, 0.0) + settings.defeat.opacity, 1.0);
        }
    }
}

// A player has a number, the machine has a smaller sign of its own.
fn plate_put(place, seat) {
    let settings = this.settings;
    if seat.is_player {
        let number = if seat.port == () { place } else { seat.port };
        this.plate = gauge_put(this.layer, settings.scene, settings.players[number], settings.place);
    } else {
        this.plate = gauge_put(this.layer, settings.scene, settings.machine.piece, settings.place);
        this.plate.size = settings.machine.size;
    }
}

fn plate_show_last() {
    this.state = "last";
    this.tick = 0;
    this.sign = this.plate_sign(this.layer, this.settings.last);
    this.sign.width = 0.0;
    this.sign.height = 0.0;
}

fn plate_show_defeat() {
    if this.sign != () {
        this.layer.remove(this.sign);
    }
    this.state = "out";
    this.tick = 0;
    this.sign = this.plate_sign(this.defeat_layer, this.settings.defeat);
}

fn plate_sign(layer, sign) {
    let place = this.settings.place;
    let shift = sign.shift;
    gauge_put(layer, this.settings.scene, sign.piece, [place[0] + shift[0], place[1] + shift[1], place[2] + shift[2]])
}
