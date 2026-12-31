// The disk the borgs of a force stand on.
// In the functions that change it, `this` is the disk, whose parts move together.

fn new_force_disk(layer, scene, settings, place) {
    let disk = new_parts(layer, scene, place);
    disk.settings = settings;
    disk.plate = disk.parts_put(settings.disk.empty.piece, [0.0, 0.0, 0.0]);
    disk
}

// Shows the borgs of a force, or an empty disk when there is none. Those the energy does not pay for are shadows.
fn disk_shows(borgs, units, paid) {
    this.parts_cut(1);
    let count = units.len();
    let kind = this.settings.disk.empty;
    if count > 0 {
        for other in this.settings.disk.kinds {
            if count >= other.from {
                kind = other;
            }
        }
    }
    this.plate.piece = kind.piece;
    this.plate.turn_x = kind.turn;
    // The rows in front go over those behind them.
    for slot in range(count - 1, -1, -1) {
        let spot = disk_spot(this.settings.borgs, count, slot);
        this.disk_put(borgs[units[slot].borg], spot, kind.turn, slot < paid);
    }
}

// Where the borg of a slot is: in a line when they are few, otherwise in rows.
fn disk_spot(settings, count, slot) {
    if count <= settings.line.most {
        let line = settings.line;
        return #{
            x: line.starts[count][0] + line.starts[count][1] * slot,
            z: if count < line.two_from { line.depths[0] } else { line.depths[1 + slot % 2] },
            size: max(min(line.size + line.growth * (line.most - count), line.largest), line.size),
            shade: 1.0,
        };
    }
    let rows = settings.rows;
    let row = 0;
    while row + 1 < rows.firsts.len() && slot >= rows.firsts[row + 1] {
        row += 1;
    }
    #{
        x: rows.step * (slot - rows.firsts[row]) - rows.starts[row % 2],
        z: rows.depth - rows.apart * row,
        size: 1.0,
        shade: 1.0 - rows.darker * row,
    }
}

// Puts a borg on the disk, which leans.
fn disk_put(borg, spot, turn, is_paid) {
    let settings = this.settings.borgs;
    let lean = turn.to_radians();
    let first = this.parts.len();
    let stand = this.parts_put(settings.stand, on_disk(lean, [spot.x, settings.height, spot.z]));
    stand.turn_x = turn;
    stand.width = spot.size;
    stand.height = spot.size;
    // The borgs go over the disk, which they would sink in.
    stand.is_over_all = true;
    if borg.contains("icon") {
        // The picture stands up on its leaning stand, whose size changes its height and its slope.
        let up = spot.size * lean.cos() ** 2 + lean.sin() ** 2;
        let back = (spot.size - 1.0) * lean.cos() * lean.sin();
        let foot = [spot.x, settings.height + settings.foot[0] * spot.size, spot.z + settings.foot[1]];
        let picture = this.parts_add(this.layer.picture(borg.icon), on_disk(lean, foot));
        picture.is_over_all = true;
        picture.turn_x = back.atan(up).to_degrees();
        picture.width = spot.size;
        picture.height = (up ** 2 + back ** 2).sqrt();
    }
    let light = if is_paid { spot.shade } else { 0.0 };
    for index in first..this.parts.len() {
        let actor = this.parts[index].actor;
        actor.paint(light, light, light);
        actor.opacity = if is_paid { 1.0 } else { settings.shadow };
    }
}

// A place on the disk, counted from its middle.
fn on_disk(lean, place) {
    [
        place[0],
        place[1] * lean.cos() - place[2] * lean.sin(),
        place[1] * lean.sin() + place[2] * lean.cos(),
    ]
}
