// The borg of a sheet, which the player turns and makes pose.
// In the functions that change it, `this` is the figure.

fn new_sheet_figure(screen, layer, thing) {
    let settings = screen.values.figure;
    let borg = screen.definitions("borgs")[thing.borg];
    let figure = #{
        layer: layer,
        actor: layer.borg(thing.borg, thing.colour, settings.clip, settings.rules),
        height: borg.sheet.height * borg.sheet.size,
        rise: borg.sheet.rise,
        // How high the camera is and how much the borg has turned, in degrees.
        pitch: settings.pitch,
        turn: 0.0,
        // Ticks before the borg can pose again.
        rest: 0,
        poses: settings.pose in borg.sequences,
    };
    figure.actor.size = borg.sheet.size;
    figure.figure_place(settings, settings.far);
    figure.figure_look(settings);
    figure
}

fn figure_place(settings, depth) {
    this.actor.place(settings.place[0], settings.place[1] + this.rise, depth);
}

// Turns around the borg, which only shows its own turn once it has arrived.
fn figure_turn(screen) {
    let settings = screen.values.figure;
    if screen.held("view_up") {
        this.pitch += settings.step;
    }
    if screen.held("view_down") {
        this.pitch -= settings.step;
    }
    if screen.held("view_right") {
        this.turn += settings.step;
    }
    if screen.held("view_left") {
        this.turn -= settings.step;
    }
}

// Turns around the borg, and makes it pose.
fn figure_update(screen) {
    let settings = screen.values.figure;
    this.figure_turn(screen);
    if this.rest > 0 {
        this.rest -= 1;
    }
    if this.rest == 0 && screen.pressed("confirm") {
        if this.poses {
            this.actor.play(settings.pose);
            this.rest = settings.pose_ticks;
        }
    } else if screen.pressed("extra") || screen.pressed("other") {
        this.pitch = settings.pitch;
        this.turn = 0.0;
        this.rest = 0;
        this.actor.play(settings.clip);
    }
    this.actor.turn_y = this.turn;
    this.figure_look(settings);
}

// The camera goes around the borg, and turns over once it is above it.
fn figure_look(settings) {
    let angle = this.pitch.to_radians();
    let height = settings.distance * sin(angle);
    let distance = settings.distance * cos(angle);
    let eye = [0.0, height + this.height, distance];
    this.layer.look(eye, [0.0, this.height, 0.0], settings.field_of_view, if distance < 0.0 { 180.0 } else { 0.0 });
}
