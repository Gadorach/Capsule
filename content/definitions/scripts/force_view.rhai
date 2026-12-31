// A force shown to its player: the disk of its borgs, the plate that names it and the one that tells its energy.
// In the functions that change it, `this` is the view, whose `settings` have the places each part goes through.

fn new_force_view(layer, scene, texts, look, settings) {
    let disk = new_force_disk(layer, scene, look, settings.disk.start);
    disk.is_waiting = true;
    disk.parts_move(disk.place_outside(settings.disk.start, settings.disk.stay));
    #{
        settings: settings,
        disk: disk,
        label: new_force_label(layer.held(settings.label.hold), scene, texts, look, settings.label.start),
        price: new_force_price(layer.held(settings.price.hold), scene, look, settings.price.start),
    }
}

// Shows a force whose first borgs are `paid`, or one that is drawn at random when there is none.
fn view_shows(borgs, force, paid, random) {
    if force == () {
        this.label.label_shows((), random);
        this.price.price_shows(());
        this.disk.disk_shows(borgs, [], 0);
    } else {
        this.label.label_shows(force.number, force.name);
        this.price.price_shows(force.cost);
        this.disk.disk_shows(borgs, force.units, paid);
    }
}

// Moves the parts by one tick. The disk goes out on its way, then waits where it starts.
fn view_draw(is_there) {
    let settings = this.settings;
    let disk = settings.disk;
    let start = this.disk.place_outside(disk.start, disk.stay);
    let out = this.disk.place_outside(disk.out, disk.stay);
    let target = if is_there {
        disk.stay
    } else if this.disk.is_waiting {
        start
    } else {
        out
    };
    this.disk.parts_slide(target, settings.share);
    if is_there {
        this.disk.is_waiting = false;
    } else if distance_squared(this.disk.place, out) < disk.near {
        this.disk.is_waiting = true;
        this.disk.parts_move(start);
    }
    this.label.parts_visit(is_there, settings.label, settings.share, settings.fading);
    this.label.plate.opacity = this.label.opacity * settings.plate_opacity;
    this.price.parts_visit(is_there, settings.price, settings.share, settings.fading);
}
