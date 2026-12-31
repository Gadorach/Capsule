// The scene of something the player gains: everything in it follows the same frame.
// In the functions that change it, `this` is the scene.

fn new_rewards_scene(screen) {
    let layer = screen.layer();
    layer.has_haze = false;
    layer.sorted = true;
    let words = screen.layer();
    words.sorted = true;
    #{ layer: layer, words: words, frame: 0.0, pieces: [], followers: [], borgs: [], named: [], glow: (), name_frame: 0 }
}

// Prepares the scene of a reward, which stays hidden.
fn rewards_build(screen, reward) {
    let settings = screen.values.kinds[reward.kind];
    let scene = if "count" in reward { `${settings.scene}_${reward.count}` } else { settings.scene };
    this.layer.clear();
    this.words.clear();
    this.layer.visible = false;
    this.words.visible = false;
    this.layer.look_with(scene);
    this.layer.light_with(scene);
    this.words.light_with(scene);
    this.pieces = this.layer.pictures(scene);
    for piece in this.pieces {
        piece.play(0);
        piece.speed = 0.0;
    }
    this.followers = [];
    this.borgs = [];
    this.named = [];
    this.glow = ();
    this.frame = 0.0;
    this.name_frame = screen.values.frames.name;
    if "gun" in settings {
        let gun = this.layer.actor("gun", 0);
        gun.repeat(0);
        this.followers.push(#{ actor: gun, piece: settings.gun, joint: 0 });
    }
    if "borgs" in settings {
        for place in settings.borgs {
            let is_previous = "is_previous" in place;
            this.rewards_add_borg(screen, if is_previous { reward.previous } else { reward.borg }, reward.colour, place);
        }
    }
    if "plate" in settings {
        this.rewards_add_name(screen, scene, settings.plate, reward.borg);
    }
    if "crystal" in settings {
        this.rewards_add_crystal(screen, reward, reward.part, settings.crystal, 0);
        this.rewards_add_label(screen, scene, reward);
    }
    if "branches" in settings {
        for part in 0..reward.count {
            let joint = this.pieces[settings.branches].branch_end(part);
            this.rewards_add_crystal(screen, reward, part + 1, settings.branches, joint);
        }
    }
    if "glow" in settings {
        let glow = this.layer.actor(scene, settings.glow.piece);
        glow.play(0);
        glow.speed = 0.0;
        glow.shows_hidden = true;
        this.glow = #{ actor: glow, joint: settings.glow.joint, frame: settings.glow.frame };
    }
}

// A borg that stands where a piece of the scene is, and strikes its pose once.
fn rewards_add_borg(screen, borg, colour, place) {
    let clips = screen.values.clips;
    let definition = screen.definitions("borgs")[borg];
    let actor = this.layer.borg(borg, colour, clips.idle, screen.values.rules);
    let pose = if clips.pose in definition.sequences { #{ clip: clips.pose, frame: screen.values.frames.pose } };
    let size = if "has_own_size" in place { definition.sheet.size } else { 1.0 };
    this.borgs.push(#{ actor: actor, piece: place.piece, pose: pose, size: size });
}

// The name of a borg, on a piece of the scene.
fn rewards_add_name(screen, scene, plate, borg) {
    let definition = screen.definitions("borgs")[borg];
    if !("name_pictures" in definition) {
        this.rewards_write_name(screen, screen.translate(definition.name));
        return;
    }
    let pictures = definition.name_pictures;
    let actor = if "reward" in pictures {
        this.layer.actor(scene, plate, #{ scene: pictures.reward, piece: 0 })
    } else {
        this.layer.actor(scene, plate)
    };
    actor.shows_hidden = true;
    this.named.push(actor);
}

// The name of a borg that has no picture of it.
fn rewards_write_name(screen, name) {
    let settings = screen.values.written;
    let actor = this.words.letter(settings.lettering, name.to_upper());
    actor.place(settings.place[0], settings.place[1], settings.place[2]);
    actor.size = settings.size;
    this.named.push(actor);
}

// A part of a borg, which hangs from a joint of a piece of the scene.
fn rewards_add_crystal(screen, reward, part, piece, joint) {
    let values = screen.values;
    let names = values.crystal;
    let file = if reward.borg in names.files {
        names.files[reward.borg]
    } else {
        names.file.start + reward.borg.sub_string(2) + names.file.end
    };
    let crystal = this.layer.picture(#{ scene: #{ file: file }, piece: values.colours.index_of(reward.colour) });
    crystal.play(0);
    crystal.speed = 0.0;
    crystal.look = part - 1;
    let picture = this.layer.picture(#{ scene: #{ file: file }, piece: names.picture });
    picture.is_flat = true;
    this.followers.push(#{ actor: crystal, picture: picture, piece: piece, joint: joint });
}

// What a part is, written before the camera.
fn rewards_add_label(screen, scene, reward) {
    let values = screen.values;
    let label = values.label;
    let number = screen.definitions("tables").borg_recipes[reward.borg].number;
    this.rewards_write(scene, label.back.piece, label.back.place, 0);
    let colour = label.colours.looks[values.colours.index_of(reward.colour)];
    this.rewards_write(scene, label.colours.piece, label.colours.place, colour);
    let weight = 10 ** (label.digits.places.len() - 1);
    for place in label.digits.places {
        this.rewards_write(scene, label.digits.piece, place, number / weight % 10);
        weight /= 10;
    }
    this.rewards_write(scene, label.part.piece, label.part.place, reward.part - 1);
}

fn rewards_write(scene, piece, place, look) {
    let actor = this.words.actor(scene, piece);
    actor.place(place[0], place[1], place[2]);
    actor.play(0);
    actor.speed = 0.0;
    actor.look = look;
    actor.shows_hidden = true;
    this.named.push(actor);
}

// Shows the scene from its first frame.
fn rewards_open() {
    this.rewards_move(0.0);
    this.layer.visible = true;
    this.words.visible = true;
}

// Puts everything as it is at a frame.
fn rewards_move(frame) {
    this.frame = frame;
    this.layer.camera_frame = frame;
    this.words.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], this.layer.field_of_view);
    for piece in this.pieces {
        piece.frame = frame;
    }
    for follower in this.followers {
        let place = this.pieces[follower.piece];
        follower.actor.follow(place, follower.joint);
        follower.actor.visible = place.is_shown;
        if "picture" in follower {
            follower.picture.visible = place.is_shown;
            follower.picture.place(follower.actor.x, follower.actor.y, follower.actor.z);
        }
    }
    for (borg, rank) in this.borgs {
        let place = this.pieces[borg.piece];
        if borg.pose != () && frame > borg.pose.frame {
            borg.actor.play(borg.pose.clip);
            this.borgs[rank].pose = ();
        }
        let actor = borg.actor;
        actor.follow(place, 0);
        actor.size *= borg.size;
        actor.visible = place.is_shown;
    }
    for actor in this.named {
        actor.visible = frame >= this.name_frame;
    }
    if this.glow != () {
        this.glow.actor.frame = frame;
        let holder = this.borgs[0].actor;
        this.glow.actor.follow(holder, holder.joint_in_slot(this.glow.joint));
        this.glow.actor.visible = frame >= this.glow.frame;
    }
}
