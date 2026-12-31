// What a player is known for: a name that goes up and a picture that turns, for each award.
// In the functions that change it, `this` is the medals.

// `awards` are those of the player, and `order` those somebody has, for every view to show them at the same time.
fn new_results_medals(settings, layer, awards, order) {
    #{ settings: settings, awards: awards, order: order, next: 0, wait: 0, names: [], pictures: [] }
}

// Goes on with the medals, and tells whether they are all there.
fn medals_update(layer, height, is_read) {
    let settings = this.settings.awards;
    this.wait -= 1;
    if this.wait <= 0 && this.next < this.order.len() {
        let award = this.order[this.next];
        this.next += 1;
        this.wait = settings.wait;
        if award in this.awards {
            this.medals_add(layer, award);
        }
    }
    for position in 0..this.names.len() {
        this.names[position].name_update(settings.names, this.names.len(), height);
    }
    for position in 0..this.pictures.len() {
        this.pictures[position].picture_update(settings.pictures, this.pictures.len());
        if is_read {
            this.pictures[position].picture_leave(this.settings.board.leaving);
        }
    }
    this.next == this.order.len() && this.wait <= 0
}

fn medals_add(layer, award) {
    let names = this.settings.awards.names;
    let pictures = this.settings.awards.pictures;
    let scene = this.settings.scene;
    let order = this.names.len();
    let name = layer.actor(scene, names.pieces[award]);
    name.opacity = 0.0;
    name.z = this.settings.board.depth + names.place[2];
    this.names.push(#{ actor: name, height: names.place[1], tick: 0, passed: order + 1, steps: 0 });

    let choice = pictures.pieces[award];
    let stand = layer.actor(scene, choice.stand);
    if "look" in choice {
        stand.look = choice.look;
    }
    let picture = layer.actor(scene, choice.piece);
    let place = [pictures.place[0] + pictures.apart / 2.0 * order, pictures.place[1], pictures.place[2]];
    stand.place(place[0], place[1], place[2]);
    picture.place(place[0], place[1], place[2]);
    this.pictures.push(#{ actors: [stand, picture], passed: order + 1, steps: 0 });
}

// Here `this` is a name.
fn name_update(settings, count, height) {
    this.tick += 1;
    let share = min(this.tick.to_float() / settings.growing, 1.0);
    this.actor.opacity = share;
    this.actor.width = settings.from[0] + (1.0 - settings.from[0]) * share;
    this.actor.height = settings.from[1] + (1.0 - settings.from[1]) * share;
    if this.tick > settings.growing {
        if this.passed < count {
            this.passed += 1;
            this.steps += settings.moving;
        }
        if this.steps > 0 {
            this.steps -= 1;
            this.height += settings.pace;
        }
    }
    this.actor.y = height + this.height;
}

// Here `this` is a picture.
fn picture_update(settings, count) {
    if this.passed < count {
        this.passed += 1;
        this.steps = settings.moving;
    }
    if this.steps > 0 {
        this.steps -= 1;
        for actor in this.actors {
            actor.x -= settings.pace;
        }
    }
    this.actors[1].turn_y += settings.turn;
}

fn picture_leave(pace) {
    for actor in this.actors {
        actor.y += pace;
    }
}
