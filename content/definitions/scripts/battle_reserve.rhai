// The borg a player can call, between the arrows that change it.
// In the functions that change it, `this` is the reserve.

fn new_battle_reserve(settings, layer) {
    let place = settings.place;
    let put = |piece, depth| gauge_put(layer, settings.scene, piece, [place[0], place[1], place[2] + depth]);
    #{
        settings: settings,
        layer: layer,
        back: put.call(settings.back, -settings.depth),
        label: put.call(settings.label, settings.depth),
        arrows: put.call(settings.arrows, settings.depth),
        // The borg that is shown, or nothing.
        borg: (),
        icon: (),
        tick: 0,
    }
}

// `unit` is the position of the unit in the battle.
fn reserve_update(screen, unit) {
    this.tick = (this.tick + 1) % this.settings.beat.ticks;
    let state = screen.battle.units[unit];
    let borg = if state.chosen == () || state.waiting.len() == 0 { () } else { state.waiting[state.chosen] };
    this.back.visible = borg != ();
    this.label.visible = borg != ();
    this.arrows.visible = borg != () && this.tick < this.settings.beat.lit;
    if borg == this.borg {
        return;
    }
    if this.icon != () {
        this.layer.remove(this.icon);
    }
    this.borg = borg;
    this.icon = if borg == () { () } else { this.reserve_icon(screen.definitions("borgs")[borg]) };
}

// The picture of a borg, or nothing when it has none.
fn reserve_icon(borg) {
    if !borg.contains("icon") {
        return;
    }
    let look = this.settings.icon;
    let icon = this.layer.picture(borg.icon);
    icon.place(look.place[0], look.place[1], look.place[2]);
    icon.width = look.size;
    icon.height = look.size;
    icon
}
