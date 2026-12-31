// The files a player of the versus can choose, one at a time.
// In the functions that change it, `this` is the panel, whose parts slide together from one file to another.

fn new_file_panel(quarter, settings) {
    let layer = quarter.layer;
    let scene = quarter.scene;
    let panel = #{
        settings: settings,
        files: quarter.files,
        still: new_parts(layer, scene, settings.start),
        moving: new_parts(layer, scene, settings.start),
        // The file that is shown, and how far it is from the middle.
        file: (),
        shift: 0.0,
        moment: 0.0,
    };
    let floor = settings.floor;
    let actor = panel.still.parts_put(floor.piece, floor.place);
    actor.size = floor.size;
    actor.turn_x = floor.turn;
    actor.look = floor.look;
    panel.box = panel.moving.parts_put(settings.box.piece, settings.box.place);
    panel.box.size = settings.box.size;
    panel.box.play(0);
    panel.box.speed = 0.0;
    panel.moving.parts_put(settings.plate.piece, settings.plate.place);
    for kind in ["borgs", "forces"] {
        panel[kind] = [];
        for offset in settings[kind] {
            let digit = panel.moving.parts_put(settings.digit.piece, offset);
            digit.width = settings.digit.size;
            digit.height = settings.digit.size;
            panel[kind].push(digit);
        }
    }
    let name = settings.name;
    panel.name = panel.moving.parts_add(layer.write(quarter.texts, ""), name.place);
    panel.name.stance = "upright";
    panel.name.colour = name.colour;
    panel
}

fn file_shows(number) {
    this.file = number;
    let file = this.files[number];
    this.box.look = number;
    show_number(this.borgs, file.borgs);
    show_number(this.forces, file.forces);
    this.name.write(file.name);
    let look = this.settings.name;
    fit_name(this.name, look, look.room);
}

fn file_draw(choice) {
    let settings = this.settings;
    if this.file == () {
        this.file_shows(choice.file);
    }
    let target = 0.0;
    // The files that are not shown are as much further than in the original as the picture is wider.
    let spread = this.still.layer.spread[0];
    if this.file != choice.file {
        let apart = settings.apart * spread;
        if this.shift.abs() >= apart / 2.0 {
            this.shift += if this.shift > 0.0 { -apart } else { apart };
            this.file_shows(choice.file);
        } else {
            target = -apart * choice.way;
        }
    }
    this.shift = step_to(this.shift, target, settings.step * spread);
    let is_there = choice.there.file;
    let place = if is_there {
        settings.stay
    } else if choice.accepted.file {
        this.still.place_outside(settings.accepted, settings.stay)
    } else {
        this.still.place_outside(settings.start, settings.stay)
    };
    this.still.parts_slide(place, settings.share);
    this.moving.parts_move(sum_places(this.still.place, [if is_there { this.shift } else { 0.0 }, 0.0, 0.0]));
    this.moment += settings.lights.step;
    if this.moment >= settings.lights.count {
        this.moment -= settings.lights.count;
    }
    this.box.frame = this.moment.to_int();
    this.box.turn_y += settings.box.turn;
}
