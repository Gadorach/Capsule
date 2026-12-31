// The dark bands above and under the battle while a camera shows something instead of following a borg.
// In the functions that change it, `this` has both bands.

fn new_battle_bars(screen, settings) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.visible = false;
    let bars = #{ settings: settings, layer: layer, parts: [], tick: 0 };
    for side in [1.0, -1.0] {
        let far = 0.0;
        let band = layer.fitted("across").held([0.0, side]);
        for part in settings.parts {
            let actor = if side > 0.0 { band.shade(part.outer, part.inner) } else { band.shade(part.inner, part.outer) };
            actor.paint(0.0, 0.0, 0.0);
            actor.width = settings.width;
            actor.height = part.height;
            bars.parts.push(#{ actor: actor, side: side, far: if side > 0.0 { far } else { far + part.height } });
            far += part.height;
        }
    }
    bars
}

// They come while something is shown, then go away.
fn bars_update(is_wanted) {
    let ticks = this.settings.ticks;
    this.tick = if is_wanted { min(this.tick + 1, ticks) } else { max(this.tick - 1, 0) };
    this.layer.visible = this.tick > 0;
    let share = this.tick.to_float() / ticks;
    let shift = this.settings.away * (1.0 - share) + this.settings.there * share;
    for part in this.parts {
        let y = this.settings.edge - shift - part.far;
        part.actor.place(-this.settings.width / 2.0, y * part.side, -this.settings.depth);
    }
}
