// What turns over what the team of the player aims at, and over the allies.
// In the functions that change it, `this` is the reticle.
// The seats and the units are given by their positions in the battle: handing them over would copy them at every step.

fn new_battle_reticle(settings, field_of_view, layer) {
    let depth = -settings.flat[0] / 2.0 / (tan((field_of_view / 2.0).to_radians()) * settings.aspect);
    #{
        settings: settings,
        layer: layer,
        depth: depth,
        allies: [],
        lost: reticle_bar(layer, settings.scene, settings.health, settings.health.lost),
        left: reticle_bar(layer, settings.scene, settings.health, settings.health.left),
        mark: layer.actor(settings.scene, settings.pieces.reached),
        ring: layer.actor(settings.scene, settings.near.piece),
        name: (),
        target: (),
        angle: 0.0,
        glow: 0.0,
        falling: 0,
    }
}

fn reticle_bar(layer, scene, settings, colour) {
    let bar = layer.actor(scene, settings.piece);
    bar.paint(colour[0], colour[1], colour[2]);
    bar.shade(colour[0], colour[1], colour[2]);
    bar
}

fn reticle_update(screen, seat, is_shown) {
    this.layer.visible = is_shown;
    if !is_shown {
        return;
    }
    if screen.runs_battle {
        this.angle += this.settings.turn;
    }
    let unit = screen.battle.seats[seat].unit;
    this.reticle_show_allies(screen, seat, unit);
    this.reticle_show_target(screen, seat, unit);
}

// What a unit aims at: another unit, or something that one has shot, which has hit points of its own and no name.
fn reticle_aim(screen, unit) {
    let thing = screen.battle.units[unit].thing;
    if thing != () {
        let is_defeated = thing.health <= 0.0;
        return #{
            number: -1 - thing.number,
            team: thing.team,
            commander: (),
            is_safe: is_defeated,
            is_defeated: is_defeated,
            health: health_left(thing.health, thing.maximum_health),
        };
    }
    let target = screen.battle.units[unit].target;
    if target == () {
        return ();
    }
    let is_defeated = screen.battle.units[target].is_defeated;
    #{
        number: target,
        team: screen.battle.units[target].team,
        commander: screen.battle.units[target].commander,
        is_safe: screen.battle.units[target].is_safe || is_defeated,
        is_defeated: is_defeated,
        health: health_left(screen.battle.units[target].health, screen.battle.units[target].maximum_health),
    }
}

// How far what it aims at is: near enough to strike, in reach of the shots, or neither.
fn reticle_reach(screen, unit, aim) {
    let ranges = this.settings.near.ranges;
    let stance = screen.battle.units[unit].stance;
    let near = if stance in ranges { ranges[stance] } else { ranges.standing };
    let reaches = screen.battle.units[unit].ranges;
    let far = if aim.team == screen.battle.units[unit].team { reaches.aid } else { reaches.shot };
    let gap = screen.battle.units[unit].target_gap;
    if gap <= reaches[near] {
        "near"
    } else if gap <= far {
        "reached"
    } else {
        "far"
    }
}

// What the player aims at, by how far it is and by what the borg does for it.
fn reticle_mark(is_friend, helps_allies, reach) {
    let friend = this.settings.friend;
    if !is_friend {
        if reach == "far" { this.settings.pieces.far } else { this.settings.pieces.reached }
    } else if !helps_allies {
        friend.mark
    } else if reach == "far" {
        friend.far
    } else {
        friend.helped
    }
}

// Puts a piece at a place of a flat layer.
fn reticle_place(part, x, y) {
    let flat = this.settings.flat;
    part.place(x - flat[0] / 2.0, (y + flat[1] / 2.0) / this.settings.squash, this.depth);
}

// The other units of the team, and what they aim at.
fn reticle_show_allies(screen, seat, player) {
    let settings = this.settings.allies;
    let team = screen.battle.units[player].team;
    let shown = 0;
    for position in 0..screen.battle.units.len() {
        if position == player || screen.battle.units[position].team != team {
            continue;
        }
        if !screen.battle.units[position].is_there || screen.battle.units[position].is_defeated {
            continue;
        }
        if shown == this.allies.len() {
            this.allies.push(#{
                mark: this.layer.actor(this.settings.scene, settings.reached),
                frame: this.layer.actor(this.settings.scene, settings.frame),
            });
        }
        let ally = this.allies[shown];
        shown += 1;
        let root = screen.battle.seats[seat].roots[position];
        // The frame goes away while others of the team aim at the ally without doing anything for it.
        ally.frame.visible = root != () && !reticle_is_followed(screen, position, team);
        if ally.frame.visible {
            this.reticle_frame(screen, player, position, ally.frame, root);
        }
        let mark = screen.battle.seats[seat].aims[position];
        let aim = if mark != () { reticle_aim(screen, position) };
        ally.mark.visible = aim != () && aim.team != team;
        if ally.mark.visible {
            ally.mark.piece = if this.reticle_reach(screen, position, aim) == "far" { settings.far } else { settings.reached };
            ally.mark.look = reticle_look(aim);
            ally.mark.turn_z = -this.angle;
            this.reticle_place(ally.mark, mark[0], mark[1]);
        }
    }
    for position in shown..this.allies.len() {
        this.allies[position].mark.visible = false;
        this.allies[position].frame.visible = false;
    }
}

// Puts its frame around an ally, `root` being where its feet are.
fn reticle_frame(screen, player, position, frame, root) {
    this.reticle_place(frame, root[0], root[1]);
}

// Whether others of the team aim at an ally without any of them doing anything for it.
fn reticle_is_followed(screen, ally, team) {
    let is_followed = false;
    for position in screen.battle.units[ally].aimed_by {
        if screen.battle.units[position].team == team {
            if screen.battle.units[position].helps_allies {
                return false;
            }
            is_followed = true;
        }
    }
    is_followed
}

// What nothing can hit does not look the same.
fn reticle_look(aim) {
    if aim.is_safe { 1 } else { 0 }
}

fn reticle_show_target(screen, seat, player) {
    let aim = reticle_aim(screen, player);
    let target = if aim != () { aim.number };
    if this.target != target {
        this.target = target;
        this.falling = 0;
        this.reticle_write(screen, if aim != () { aim.commander });
    }
    let mark = screen.battle.seats[seat].aims[player];
    let is_shown = aim != () && mark != ();
    for part in [this.mark, this.ring, this.left, this.lost] {
        part.visible = is_shown;
    }
    if this.name != () {
        this.name.visible = is_shown;
    }
    if !is_shown {
        return;
    }
    let reach = this.reticle_reach(screen, player, aim);
    let helps_allies = screen.battle.units[player].helps_allies;
    let is_friend = aim.team == screen.battle.units[player].team;
    let is_still = is_friend && !helps_allies;
    this.mark.piece = this.reticle_mark(is_friend, helps_allies, reach);
    for part in [this.mark, this.ring] {
        part.look = if is_still { 0 } else { reticle_look(aim) };
        part.turn_z = if is_still { 0.0 } else { this.angle };
        this.reticle_place(part, mark[0], mark[1]);
    }
    this.ring.visible = reach == "near" && !is_friend;
    this.reticle_glow(reach == "near");
    this.reticle_show_health(aim, mark);
    if this.name != () {
        let settings = this.settings.name;
        this.name.x = mark[0] + settings.place[0];
        this.name.y = mark[1] + settings.place[1] + settings.height;
    }
}

// The ring goes out again and again.
fn reticle_glow(is_near) {
    let settings = this.settings.near;
    this.glow = if is_near && this.glow + settings.glow_turn < settings.glow_end { this.glow + settings.glow_turn } else { 0.0 };
    this.ring.opacity = (1.0 + cos(this.glow.to_radians())) / 2.0;
}

// The bar of what is left lies over the one of what is lost, which shrinks once nothing is left.
fn reticle_show_health(aim, mark) {
    let settings = this.settings.health;
    this.falling = if aim.is_defeated { this.falling + 1 } else { 0 };
    this.left.visible = !aim.is_defeated;
    this.lost.visible = this.falling < settings.ticks;
    this.left.width = aim.health;
    this.lost.width = 1.0 - this.falling.to_float() / settings.ticks;
    for bar in [this.left, this.lost] {
        bar.height = 1.0 / this.settings.squash;
        this.reticle_place(bar, mark[0] + settings.place[0], mark[1] + settings.place[1]);
    }
}

// The name of who leads the unit, if it is known.
fn reticle_write(screen, commander) {
    let settings = this.settings.name;
    if this.name != () {
        this.layer.remove(this.name);
        this.name = ();
    }
    if commander == () {
        return;
    }
    let name = screen.translate(screen.definitions("commanders")[commander].name);
    this.name = this.layer.write(settings.texts, name);
    this.name.size = settings.size;
    this.name.advance = settings.advance;
    this.name.colour = settings.colour;
}
