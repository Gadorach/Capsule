// What the player has used of the quick moves of the borg, or of its jumps, under the battle.
// In the functions that change it, `this` is the gauge.

fn new_battle_boost(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        gauge: gauge_put(layer, settings.scene, settings.gauge.piece, settings.gauge.place),
        jumps: [],
        borgs_left: (),
        left: (),
        change: 0,
    }
}

// `position` is the one of the unit in the battle.
fn boost_update(screen, position) {
    let unit = screen.battle.units[position];
    if this.borgs_left != unit.waiting {
        this.borgs_left = unit.waiting;
        this.boost_build_jumps(if unit.boosts_until_empty { 0 } else { unit.maximum_air_jumps });
    }
    let is_well = unit.is_there && !unit.is_defeated;
    let used = 1.0 - unit.gauge / unit.maximum_gauge;
    this.gauge.visible = is_well && unit.boosts_until_empty && used != 0.0;
    this.gauge.look = used;
    let left = unit.maximum_air_jumps - unit.air_jumps;
    this.boost_show_jumps(left, is_well && !unit.boosts_until_empty && unit.air_jumps > 0);
}

// Puts a mark for each jump of the borg, one up and one down, or none when the gauge tells what is used.
fn boost_build_jumps(count) {
    for jump in this.jumps {
        this.layer.remove(jump);
    }
    this.jumps = [];
    this.left = ();
    let settings = this.settings.jumps;
    let x = settings.x - settings.step * (count - 1) / 2.0 - settings.shift;
    for position in 0..count {
        let side = settings.sides[position % settings.sides.len()];
        let jump = gauge_put(this.layer, this.settings.scene, settings.piece, [x, side.y, settings.z]);
        jump.turn_z = side.turn;
        jump.size = settings.size;
        this.jumps.push(jump);
        x += settings.step;
    }
}

// The jump that has just been made goes out slowly.
fn boost_show_jumps(left, is_shown) {
    for jump in this.jumps {
        jump.visible = is_shown;
    }
    if !is_shown {
        this.left = ();
        return;
    }
    if this.left != left {
        this.left = left;
        this.change = this.settings.jumps.ticks;
    }
    this.change = max(this.change - 1, 0);
    for position in 0..this.jumps.len() {
        this.jumps[position].look = if position > left {
            1.0
        } else if position == left {
            1.0 - this.change.to_float() / this.settings.jumps.ticks
        } else {
            0.0
        };
    }
}
