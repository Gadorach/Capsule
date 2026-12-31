// The player chooses one of the forces of the garage, then fights with what the energy pays for.
// The arguments are what the map of the campaign knows of the battle, with the energy and how to go back.

fn start(screen) {
    let values = screen.values;
    screen.background(0.0, 0.0, 0.0);
    let layer = screen.layer();
    layer.light_with("choice");
    layer.has_haze = false;
    layer.sorted = true;
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    this.kept = screen.saved("campaign");
    this.kept.stock_complete(screen);
    let forces = this.kept.stock_ready_forces(screen, screen.arguments.energy);
    let position = 0;
    for (force, index) in forces {
        if force.number == this.kept.force + 1 {
            position = index;
        }
    }
    let look = screen.definitions("tables").force_look;
    this.panel = new_force_panel(layer, "choice", "messages", look, values.panel, forces);
    this.panel.force_panel_show(screen.definitions("borgs"), position);
    this.state = "arriving";
    this.tick = 0;
    screen.music(values.music);
    screen.fade_in([0.0, 0.0, 0.0], values.fades.arriving);
}

fn becomes(state) {
    this.state = state;
    this.tick = 0;
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    switch this.state {
        "arriving" => if !screen.is_fading {
            this.becomes("ready");
        },
        "ready" => if this.tick > values.ready {
            this.panel.force_panel_becomes("choosing");
            this.becomes("choosing");
        },
        "choosing" => this.choose(screen, values),
        "chosen" => if this.tick > values.chosen {
            this.leave(screen, values.fades.battle);
        },
        "leaving" => if !screen.is_fading {
            this.open_next(screen, values);
            return;
        },
    }
    this.panel.force_panel_draw();
}

fn choose(screen, values) {
    let sounds = values.sounds;
    if this.panel.force_panel_move(screen.definitions("borgs"), screen) {
        screen.sound(sounds.move);
    }
    if screen.pressed("cancel") {
        this.next = "campaign";
        screen.sound(sounds.cancel);
        this.leave(screen, values.fades.leaving);
    } else if screen.pressed("extra") {
        this.next = "garage";
        screen.sound(sounds.accept);
        this.leave(screen, values.fades.leaving);
    } else if accepts(screen) {
        let force = this.panel.force_panel_chosen();
        if force == () || force.paid == 0 {
            screen.sound(sounds.refuse);
            return;
        }
        this.next = "battle";
        this.port = accepting_port(screen);
        screen.sound(sounds.accept);
        this.panel.force_panel_becomes("chosen");
        this.becomes("chosen");
    }
}

fn leave(screen, ticks) {
    this.panel.force_panel_becomes(if this.next == "battle" { "chosen" } else { "waiting" });
    screen.fade_out([0.0, 0.0, 0.0], ticks);
    screen.silence(ticks);
    this.becomes("leaving");
}

// The force that is shown stays the one of the player, unless the player goes back.
fn open_next(screen, values) {
    let arguments = screen.arguments;
    if this.next == "campaign" {
        screen.open(values.campaign, arguments.back);
        return;
    }
    let force = this.panel.force_panel_chosen();
    if force != () {
        this.kept.force = force.number - 1;
        screen.keep("campaign", this.kept);
    }
    if this.next == "garage" {
        screen.open(values.garage, #{ limit: arguments.energy, back: #{ screen: "force_choice", arguments: arguments } });
        return;
    }
    arguments.port = this.port;
    arguments.squad = this.kept.stock_units(this.kept.force).extract(0, force.paid);
    screen.open(values.battle, arguments);
}
