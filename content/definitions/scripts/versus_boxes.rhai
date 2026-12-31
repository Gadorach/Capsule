// The boxes that fall in the room of the versus, one for each file that is loaded.
// In the functions that change it, `this` is the whole of them.

fn new_versus_boxes(layer, places, settings) {
    let boxes = #{ settings: settings, frame: 0.0, boxes: [] };
    for (spot, index) in places {
        let actor = put_plain(layer, settings.scene, settings.piece, spot.place);
        actor.versus_box(index);
        actor.turn_y = spot.turn;
        actor.y += settings.height;
        actor.visible = false;
        boxes.boxes.push(#{ actor: actor, floor: spot.place[1], speed: settings.speed, is_down: false });
    }
    boxes
}

// Gives a box the colour of a file, its lights being ready to run.
fn versus_box(file) {
    this.look = file;
    this.play(0);
    this.speed = 0.0;
}

// Moves the boxes of the files by one tick, and tells how many of them reach the floor.
fn boxes_draw(files, is_there) {
    let settings = this.settings;
    this.frame = (this.frame + settings.frames) % settings.length;
    let landed = 0;
    for index in 0..this.boxes.len() {
        let actor = this.boxes[index].actor;
        actor.visible = is_there && index < files;
        if index >= files {
            continue;
        }
        actor.frame = this.frame.to_int();
        if this.boxes[index].is_down {
            continue;
        }
        actor.y += this.boxes[index].speed;
        this.boxes[index].speed += settings.weight;
        if actor.y <= this.boxes[index].floor {
            actor.y = this.boxes[index].floor;
            this.boxes[index].is_down = true;
            landed += 1;
        }
    }
    landed
}
