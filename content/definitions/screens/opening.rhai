// The logos, then the two borgs that fight in the room until the logo of the game is complete.

fn start(screen) {
    let values = screen.values;
    screen.background(0, 0, 0);
    this.is_leaving = false;
    this.stage = 0;
    this.step = -1;
    this.waiting = 0;
    this.echo = 0.0;
    this.camera = 0.0;
    this.last_camera = 0.0;
    this.build(screen, values);
    follow_options(screen, screen.definitions("screens")[values.next].values.panel, values.music_share);
    this.flight = ();
    // The logos are only shown when the game starts without the launcher.
    if "follows_launcher" in screen.arguments {
        this.logos = ();
        this.take_off(screen, values);
    } else if "skips_logos" in screen.arguments {
        this.logos = ();
        // The room stays hidden until the first step makes it appear.
        screen.veil([0, 0, 0], 1);
    } else {
        this.logos = screen.layer().actor("logos", 0);
        // They do not cover the sides of a picture of another shape.
        this.layer.visible = false;
        this.logos_tick = 0;
        screen.fade_in([0, 0, 0], values.logos.fade);
    }
}

fn build(screen, values) {
    let layer = screen.layer();
    layer.look_with("title");
    layer.light_with("title");
    this.layer = layer;
    // The room is the one of the title, seen from everywhere.
    let title = screen.definitions("screens")[values.next].values;
    add_pieces(layer, "room", values.shadows);
    add_pieces(layer, "title", title.room);
    add_pieces(layer, "room", values.room);
    this.frame = put_logo(layer, title.logo, values.falling.frame);
    this.falling = [];
    this.logo_ticks = 0;
    for piece in values.falling.pieces {
        let gears = title.logo_gears.filter(|gear| gear.piece == piece.piece);
        let actor = put_logo(layer, title.logo, piece.piece);
        actor.visible = false;
        this.falling.push(#{
            actor: actor,
            rest: actor.y,
            state: "waiting",
            tick: 0,
            height: values.falling.height,
            speed: values.falling.kinds[piece.kind].speed,
            turn: 0.0,
            gear_turn: if gears.is_empty() { 0.0 } else { gears[0].turn },
        });
    }
    // What is around the name reaches the sides, the name keeping its size.
    let maker = layer.reaching_from(values.maker.rim);
    this.sky = maker.actor("title", values.maker.sky);
    this.sky.play(0);
    this.sky.speed = 0;
    this.name = maker.actor("title", values.maker.name);
    this.figures = #{};
    for name in values.borgs.keys() {
        this.figures[name] = this.new_figure(screen, values, values.borgs[name]);
    }
    this.flames_tick = 0;
    this.trails = this.hidden_pieces(values.trails.pieces.map(|trail| trail.piece));
    this.trails_tick = 0;
    this.shards = [];
    this.flash = this.hidden_pieces(values.flash.pieces);
    this.glow = put_logo(layer, title.logo, values.flash.glow.piece);
    this.glow.visible = false;
    this.flash_tick = 0;
    this.rights = add_rights(screen, layer, title.rights);
    for actor in this.rights {
        actor.visible = false;
    }
}

// A borg, with its ribbon, its shadows and the flames of its jets.
fn new_figure(screen, values, name) {
    let layer = this.layer;
    let borg = screen.definitions("borgs")[name];
    let manner = values.manner;
    let actor = layer.borg(name, manner.colour, manner.rest, manner.rules);
    actor.visible = false;
    let flames = [];
    let jets = if "jets" in borg { borg.jets } else { [] };
    for jet in jets {
        for flame in jet.flames {
            let shown = layer.picture(flame.picture);
            shown.visible = false;
            flames.push(#{ actor: shown, flame: flame, jet: jet.number, flicker: jet.flicker });
        }
    }
    #{
        actor: actor,
        // What its script said last, so that nothing is done twice.
        mark: 0,
        thinning: 0,
        trail: borg.trails[values.ribbon.trail],
        // The ribbon it leaves, and the clip it goes with.
        ribbon: (),
        ribbon_clip: (),
        shadows: new_figure_shadows(screen, layer, name, values.shadow),
        flames: flames,
    }
}

fn add_pieces(layer, scene, ranges) {
    let actors = [];
    for range in ranges {
        for piece in range[0]..=range[1] {
            actors.push(layer.actor(scene, piece));
        }
    }
    actors
}

fn hidden_pieces(pieces) {
    let layer = this.layer;
    pieces.map(|piece| {
        let actor = layer.actor("room", piece);
        actor.play(0);
        actor.speed = 0;
        actor.visible = false;
        actor
    })
}

fn update(screen) {
    let values = screen.values;
    if this.logos != () {
        this.show_logos(screen, values.logos);
        if this.logos != () {
            return;
        }
    }
    if this.is_leaving {
        return;
    }
    if screen.pressed("start") {
        this.leave(screen, values);
        return;
    }
    if this.flight != () {
        this.fly(values);
        return;
    }
    this.last_step = this.step;
    this.go_on(screen, values);
    if this.is_leaving {
        return;
    }
    if this.step == this.last_step {
        this.camera = min(this.camera + 1.0, this.last_camera);
    }
    this.layer.camera_frame = this.camera;
    this.show_echo(screen, values.echo, values.steps[this.step]);
    this.move_trails(values.trails);
    this.move_figures(screen, values);
    for name in this.figures.keys() {
        this.figures[name].shadows.figure_shadows_follow(this.figures[name].actor);
    }
    this.move_flames();
    this.move_shards(values.shards);
    this.move_maker(values.maker);
    this.move_falling(screen, values.falling);
    this.move_flash(screen, values.flash);
    for actor in this.rights {
        actor.visible = this.stage >= values.rights_stage;
    }
}

fn show_logos(screen, logos) {
    this.logos_tick += 1;
    if this.logos_tick == logos.fade + logos.wait {
        screen.fade_out([0, 0, 0], logos.fade);
    } else if this.logos_tick >= logos.wait + 2 * logos.fade {
        this.logos.visible = false;
        this.logos = ();
        this.layer.visible = true;
    }
}

// The camera starts from the desk, where the launcher has left it, and goes to the first shot of the fight.
fn take_off(screen, values) {
    let flight = values.flight;
    let shot = values.steps[flight.step].shot;
    this.flight = #{ tick: 0, from: this.view(flight.shot), to: this.view(shot) };
    // The launcher shows a logo of its own.
    this.frame.visible = false;
    this.sky.visible = false;
    this.name.visible = false;
    screen.music(flight.music);
    this.fly(values);
}

// Where the camera is at the beginning of a shot, and what it looks at.
fn view(shot) {
    this.layer.look_with(shot.scene);
    this.layer.camera_frame = if "first" in shot { shot.first } else { 0 };
    #{ eye: this.layer.camera_eye, focus: this.layer.camera_focus, field_of_view: [this.layer.field_of_view] }
}

fn fly(values) {
    let flight = values.flight;
    let from = this.flight.from;
    let to = this.flight.to;
    // It starts and stops slowly.
    let share = (1.0 - cos(PI() * this.flight.tick / flight.ticks)) / 2.0;
    this.layer.look(
        between(from.eye, to.eye, share),
        between(from.focus, to.focus, share),
        between(from.field_of_view, to.field_of_view, share)[0]
    );
    this.flight.tick += 1;
    if this.flight.tick > flight.ticks {
        this.flight = ();
        this.frame.visible = true;
        // The next tick begins the step.
        this.step = flight.step - 1;
        this.stage = values.maker.stage;
        this.camera = 0.0;
        this.last_camera = 0.0;
    }
}

// What is at some share of the way between two lists of numbers.
fn between(from, to, share) {
    let parts = [];
    for (part, index) in from {
        parts.push(part + (to[index] - part) * share);
    }
    parts
}

fn go_on(screen, values) {
    if this.waiting > 0 {
        this.waiting -= 1;
    }
    while this.step < 0 || this.is_step_over(values.steps[this.step]) {
        this.step += 1;
        if this.step == values.steps.len() {
            this.leave(screen, values);
            return;
        }
        this.begin(screen, values, values.steps[this.step]);
    }
}

// A step without a number of ticks lasts as long as the movement of the camera.
fn is_step_over(step) {
    if "wait" in step { this.waiting <= 0 } else { this.camera >= this.last_camera }
}

fn begin(screen, values, step) {
    if "stage" in step {
        this.stage = step.stage;
    }
    if "fade_in" in step {
        screen.fade_in([0, 0, 0], step.fade_in);
    }
    if "music" in step {
        screen.music(step.music);
    }
    if "sound" in step {
        screen.sound(step.sound);
    }
    if "shot" in step {
        let shot = step.shot;
        this.layer.look_with(shot.scene);
        this.camera = if "first" in shot { shot.first } else { 0 } + 0.0;
        this.last_camera = if "last" in shot { shot.last } else { this.layer.camera_length } + 0.0;
    }
    if "plays" in step {
        for name in step.plays.keys() {
            let movement = step.plays[name];
            if movement in values.plays {
                movement = screen.translate(values.plays[movement]);
            }
            this.figures[name].actor.play(movement);
            this.figures[name].mark = 0;
        }
    }
    if "shows" in step {
        this.figures[step.shows].actor.visible = true;
    }
    if "wait" in step {
        this.waiting = step.wait;
    }
}

fn show_echo(screen, echo, step) {
    this.echo = if !("echo" in step) {
        0.0
    } else if step.echo == "held" {
        echo.opacity
    } else {
        this.echo - echo.opacity / echo.ticks
    };
    screen.echo(this.echo, echo.size);
}

// Does what the scripts of the borgs say.
fn move_figures(screen, values) {
    let marks = values.manner.marks;
    let leaving = values.leaving;
    for name in this.figures.keys() {
        let figure = this.figures[name];
        let actor = figure.actor;
        let said = if actor.mark == figure.mark { 0 } else { actor.mark };
        figure.mark = actor.mark;
        if figure.ribbon != () && actor.clip != figure.ribbon_clip {
            this.layer.remove(figure.ribbon);
            figure.ribbon = ();
        }
        if said == marks.ribbon {
            figure.ribbon = this.layer.trail(actor, figure.trail, values.manner.rules);
            figure.ribbon_clip = actor.clip;
        } else if said == marks.landing {
            this.raise_shards(screen, values.shards, actor);
        } else if said == marks.leaving {
            figure.thinning = leaving.ticks;
            actor.cover(leaving.colour[0], leaving.colour[1], leaving.colour[2]);
            screen.sound(leaving.sound);
        } else if figure.thinning > 0 {
            figure.thinning -= 1;
            actor.thin(leaving, figure.thinning);
        }
        this.figures[name] = figure;
    }
}

// The flames of the jets, whose size never stays the same.
fn move_flames() {
    this.flames_tick += 1;
    for name in this.figures.keys() {
        let figure = this.figures[name];
        for (burning, position) in figure.flames {
            let actor = burning.actor;
            actor.visible = figure.actor.visible && burning.jet in figure.actor.jets;
            if actor.visible {
                let flame = burning.flame;
                let flicker = burning.flicker;
                let size = flicker.sizes[(this.flames_tick + position) / flicker.ticks % flicker.sizes.len()];
                let joint = figure.actor.joint_in_slot(flame.joint);
                actor.follow(figure.actor, joint, flame.offset, flame.rotation);
                actor.width *= size[0] * flame.size;
                actor.height *= size[1] * flame.size;
                actor.depth *= size[2] * flame.size;
            }
        }
    }
}

fn thin(leaving, left) {
    let share = sin_of_quarter(left / leaving.ticks.to_float());
    let width = leaving.width + (1.0 - leaving.width) * share;
    this.width = width;
    this.depth = width;
    this.height = leaving.height - (leaving.height - 1.0) * width;
    this.visible = left > 0;
}

// Sine of a share of a quarter turn.
fn sin_of_quarter(share) {
    sin(share * PI() / 2.0)
}

// A trail stays where its borg was when it became visible.
fn move_trails(trails) {
    if this.stage < trails.stage || this.trails_tick > trails.ticks {
        return;
    }
    this.trails_tick += 1;
    for (actor, place) in this.trails {
        let figure = this.figures[trails.pieces[place].figure].actor;
        actor.visible = this.trails_tick <= trails.ticks;
        actor.speed = 1;
        if !figure.visible {
            actor.follow(figure, figure.joint_in_slot(trails.joint));
        }
    }
}

fn raise_shards(screen, shards, figure) {
    let actor = this.layer.actor("effects", shards.piece);
    actor.place_under(figure);
    actor.turn_y = screen.random(shards.turns);
    this.shards.push(#{ actor: actor, tick: 0 });
}

fn move_shards(shards) {
    for (shard, place) in this.shards {
        shard.actor.size = value_at(shards.sizes, shard.tick);
        shard.actor.opacity = value_at(shards.opacities, shard.tick);
        shard.actor.visible = shard.tick < shards.ticks;
        this.shards[place].tick += 1;
    }
}

fn place_under(figure) {
    this.follow(figure, 0);
    this.turn_x = 0;
    this.turn_z = 0;
}

// Value of a curve made of ticks and values at some tick.
fn value_at(curve, tick) {
    let last = curve[0];
    for point in curve {
        if tick < point[0] {
            return last[1] + (point[1] - last[1]) * (tick - last[0]) / (point[0] - last[0]).to_float();
        }
        last = point;
    }
    last[1]
}

fn move_maker(maker) {
    this.sky.visible = this.sky.visible && this.stage <= maker.stage;
    if this.stage == maker.stage {
        this.sky.speed = 1;
    }
    if this.stage >= maker.stage && this.name.visible {
        this.name.opacity -= maker.fading;
        this.name.visible = this.name.opacity > 0;
    }
}

fn move_falling(screen, falling) {
    if this.stage < falling.stage {
        return;
    }
    this.logo_ticks += 1;
    for (piece, place) in this.falling {
        let settings = falling.pieces[place];
        let kind = falling.kinds[settings.kind];
        switch piece.state {
            "waiting" => {
                piece.tick += 1;
                if piece.tick >= settings.delay {
                    piece.state = "falling";
                    piece.actor.visible = true;
                }
            }
            "falling" => {
                piece.height += piece.speed;
                piece.speed += kind.acceleration;
                if piece.height <= kind.stop {
                    piece.height = kind.stop;
                    piece.state = settings.kind;
                    piece.tick = 0;
                    if "sound" in settings {
                        screen.sound(settings.sound);
                    }
                }
            }
            "letter" => {
                let is_shaking = piece.tick < falling.shaking.len();
                piece.height = if is_shaking { falling.shaking[piece.tick] } else { 0.0 };
                piece.tick += 1;
                if !is_shaking {
                    piece.state = "still";
                }
            }
            "screw" => if this.stage >= falling.screwing.stage {
                piece.state = "screwing";
                if "turning_sound" in settings {
                    screen.sound(settings.turning_sound);
                }
            },
            "screwing" => {
                piece.tick += 1;
                piece.height -= kind.stop / falling.screwing.ticks;
                piece.turn += falling.screwing.turn;
                piece.actor.spin_y += piece.turn;
                if piece.tick >= falling.screwing.ticks {
                    piece.state = "still";
                    piece.height = 0.0;
                    piece.actor.spin_y = 0;
                }
            }
        }
        piece.actor.y = piece.rest + piece.height;
        piece.actor.spin_y += piece.gear_turn;
        this.falling[place] = piece;
    }
}

fn move_flash(screen, flash) {
    if this.stage < flash.stage {
        return;
    }
    if this.flash_tick == 0 {
        screen.sound(flash.sound);
    }
    this.flash_tick += 1;
    for actor in this.flash {
        actor.visible = this.flash_tick <= flash.ticks;
        actor.speed = 1;
    }
    this.glow.opacity = value_at(flash.glow.opacities, this.flash_tick);
    this.glow.visible = this.glow.opacity > 0.0;
    let left = 2 * flash.lights_fade + flash.lights_wait - this.flash_tick;
    let share = min(this.flash_tick, left) / flash.lights_fade.to_float();
    this.layer.change_lights(flash.lights.map(|grey| [grey, grey, grey]), max(0.0, min(share, 1.0)));
}

// Once the logo is complete the title goes on with it, else it starts by itself.
fn leave(screen, values) {
    this.is_leaving = true;
    if this.stage >= values.rights_stage {
        screen.open(values.next, #{ silent: true, follows_opening: true, logo_ticks: this.logo_ticks });
    } else {
        screen.open(values.next);
    }
}
