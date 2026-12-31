// Those who fight, each one with a disk, a force and what tells who it is.
// In these functions, `this` is the opening.

fn show_fighter(screen, layer, fighter) {
    let settings = this.settings.fighters;
    let scene = this.settings.scene;
    let side = fighter.side;
    this.slide(layer.actor(scene, fighter.disk.piece), fighter.disk.place, settings.disks, [0.0, 0.0, 0.0], side);
    if fighter.picture != () {
        let shown = fighter.picture;
        let picture = if "own" in shown {
            layer.actor(scene, shown.piece, shown.own)
        } else {
            layer.actor(scene, shown.piece)
        };
        if "look" in shown {
            picture.look = shown.look;
        }
        this.slide(picture, shown.place, settings.pictures, [0.0, 0.0, 0.0], side);
    }
    this.show_force(settings, layer, screen.definitions("borgs"), fighter);
    if fighter.name != () {
        this.show_name(screen, layer, fighter);
    }
}

// The whole force, in rows.
fn show_force(settings, layer, borgs, fighter) {
    let rows = settings.rows;
    let squad = fighter.squad;
    let side = fighter.side;
    let first = (min(squad.len(), rows.length) - 1) / -2.0 * rows.step[0];
    for position in 0..squad.len() {
        let row = position / rows.length;
        let miniature = layer.picture(borgs[squad[position].borg].icon);
        let x = first + row * rows.shift + position % rows.length * rows.step[0];
        this.slide(miniature, fighter.force_place, settings.borgs, [x * side, row * rows.step[1], -row], side);
    }
}

// Makes something come to its place from the side of its team.
fn slide(actor, place, settings, shift, side) {
    if "size" in settings {
        actor.width = settings.size;
        actor.height = settings.size;
    }
    let slider = #{ actor: actor, x: place[0], shift: shift[0], far: -settings.far * side };
    actor.place(slider.x + slider.far, place[1] + shift[1], settings.depth + shift[2]);
    this.sliding.push(slider);
}

fn move_fighters(settings) {
    let left = 1.0 - min(this.tick.to_float() / settings.ticks, 1.0);
    for slider in this.sliding {
        slider.actor.x = slider.x + if left > 0.0 { slider.far * left } else { slider.shift };
    }
}
