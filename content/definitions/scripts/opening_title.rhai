// The two letters of a battle that starts, and its number when the battles follow one another.

fn new_opening_title(layer, settings) {
    let title = settings.title;
    let burst = put(layer, settings.scene, title.burst, [0.0, 0.0, title.burst_depth]);
    burst.visible = false;
    let actor = put(layer, settings.scene, title.piece, [0.0, 0.0, title.from]);
    actor.opacity = 0.0;
    #{ actor: actor, burst: burst }
}

// The letters come from the player, shake, then something bursts behind them.
fn move_title(screen, settings, tick) {
    let title = settings.title;
    let actor = this.actor;
    let burst = this.burst;
    let share = min(tick.to_float() / title.ticks, 1.0);
    actor.z = title.from + (title.to - title.from) * share;
    actor.opacity = min(share * 2.0, 1.0);
    let shaking = tick - title.ticks;
    let is_small = shaking > 0 && shaking < title.ticks && ((title.ticks - shaking) & title.blink) != 0;
    actor.size = if is_small { title.small } else { 1.0 };
    let bursting = shaking - title.ticks;
    if bursting == 0 {
        screen.sound(settings.sounds.burst);
    }
    burst.visible = bursting > 0;
    let size = min(max(bursting, 0).to_float() / title.ticks, 1.0);
    burst.width = size;
    burst.height = size;
}

fn new_opening_number(layer, settings, number) {
    let look = settings.number;
    let place = [look.place[0], look.place[1], look.from];
    let actors = [put(layer, settings.scene, look.piece, place)];
    for (figure, position) in figures(number, look.most) {
        let shift = [look.digits[position], look.digit_place[0], look.digit_place[1]];
        let digit = put(layer, settings.scene, look.digit, sum_places(place, shift));
        digit.look = figure;
        actors.push(digit);
    }
    #{ actors: actors, z: look.from }
}

fn move_number(look, tick) {
    let z = look.from + (look.to - look.from) * min(tick.to_float() / look.ticks, 1.0);
    for actor in this.actors {
        actor.z += z - this.z;
    }
    this.z = z;
}
