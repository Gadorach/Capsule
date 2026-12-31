// What turns, shines and flies behind those who fight.
// In the functions that change it, `this` is the background.

fn new_opening_background(layer, settings) {
    let scene = settings.scene;
    let still = settings.background.still;
    put(layer, scene, still.piece, still.place);
    #{
        layer: layer,
        scene: scene,
        turning: settings.background.turning.map(|part| put(layer, scene, part.piece, part.place)),
        lightning: put(layer, scene, settings.lightning.piece, settings.lightning.place),
        rays: [],
        flashes: [],
    }
}

fn move_background(screen, settings, tick) {
    let background = settings.background;
    for (actor, position) in this.turning {
        actor.turn_z += background.turning[position].turn;
        actor.look = tick * background.look_speed % background.last_look;
    }
    this.move_lightning(screen, settings.lightning, tick);
    this.move_rays(screen, settings.rays);
}

fn move_lightning(screen, settings, tick) {
    this.lightning.turn_z += settings.turn;
    let size = if (tick & settings.blink) == 0 { 1.0 } else { settings.small };
    this.lightning.width = size;
    this.lightning.height = size;
    if tick % settings.delay == 0 {
        let actor = put(this.layer, this.scene, settings.flash, settings.place);
        actor.turn_x = screen.random(settings.draws) * settings.flash_turn_x;
        actor.turn_z = screen.random(settings.draws) * settings.flash_turn_z;
        this.flashes.push(#{ actor: actor, tick: 0 });
    }
    let last = settings.sizes[settings.sizes.len() - 1][0];
    for flash in this.flashes {
        if flash.tick > last {
            this.layer.remove(flash.actor);
        } else {
            let sizes = flash_size(settings.sizes, flash.tick);
            flash.actor.width = sizes[0];
            flash.actor.height = sizes[1];
            flash.actor.depth = sizes[2];
        }
    }
    this.flashes = this.flashes.filter(|flash| flash.tick <= last).map(|flash| #{ actor: flash.actor, tick: flash.tick + 1 });
}

// Width, height and depth between two of the moments of a list.
fn flash_size(sizes, tick) {
    let next = 1;
    while next < sizes.len() - 1 && sizes[next][0] <= tick {
        next += 1;
    }
    let before = sizes[next - 1];
    let after = sizes[next];
    let share = (tick - before[0]).to_float() / (after[0] - before[0]);
    [
        before[1] + (after[1] - before[1]) * share,
        before[2] + (after[2] - before[2]) * share,
        before[3] + (after[3] - before[3]) * share,
    ]
}

fn move_rays(screen, settings) {
    for number in 0..settings.each_tick {
        let life = settings.lives[screen.random(settings.lives.len())];
        let speed = settings.speeds[screen.random(settings.speeds.len())] / life;
        let direction = (screen.random(settings.directions) * settings.direction_turn).to_radians();
        let actor = this.layer.actor(this.scene, settings.piece);
        actor.width = settings.thickness;
        actor.height = settings.length / life;
        let speeds = [speed * cos(direction), speed * sin(direction), -settings.depth / life];
        this.rays.push(#{
            actor: actor,
            place: [0.0, 0.0, settings.depth],
            speed: speeds,
            gain: [speeds[0] * settings.growth / life, speeds[1] * settings.growth / life],
        });
    }
    let left = [];
    for ray in this.rays {
        ray.place = [ray.place[0] + ray.speed[0], ray.place[1] + ray.speed[1], ray.place[2] + ray.speed[2]];
        ray.speed[0] += ray.gain[0];
        ray.speed[1] += ray.gain[1];
        if ray.place[2] > 0.0 {
            this.layer.remove(ray.actor);
            continue;
        }
        ray.actor.place(ray.place[0], ray.place[1], ray.place[2]);
        ray.actor.aim(ray.speed, [-ray.place[0], -ray.place[1], -ray.place[2]]);
        left.push(ray);
    }
    this.rays = left;
}
