// What stays around the list of the collection: the buttons, the arrows and the bar.
// In the functions that change it, `this` is the frame.

fn new_collection_frame(screen, layer) {
    let settings = screen.values.frame;
    let frame = #{ buttons: [], arrows: [], bar: (), bar_top: 0.0, tick: 0, bar_tick: 0 };
    for row in screen.definitions("tables")[settings.table].rows {
        let kind = settings.kinds[row.kind];
        let around = layer.held(settings.holds[kind]);
        around = if row.piece == settings.opening {
            layer.opened(settings.seam).opened_upwards(settings.seam_upwards)
        } else if kind == "bar" {
            around.fitted("reaching")
        } else {
            around
        };
        let actor = put_straight(around, "list", row.piece, row.place);
        switch kind {
            "button" => frame.buttons.push(#{ actor: actor, piece: row.piece }),
            "arrow_up" => frame.arrows.push(actor),
            "arrow_down" => {
                actor.turn_z = 180.0;
                frame.arrows.push(actor);
            }
            "bar" => {
                frame.bar = actor;
                frame.bar_top = row.place[1];
            }
            _ => (),
        }
    }
    frame
}

// Makes the buttons, the arrows and the bar blink, the bar being on a line that is lower than the first one.
fn collection_frame_draw(settings, lower) {
    this.tick += 1;
    let is_second = this.tick % settings.button.ticks >= settings.button.second;
    for button in this.buttons {
        button.actor.piece = button.piece + if is_second { 1 } else { 0 };
    }
    for arrow in this.arrows {
        arrow.visible = this.tick % settings.arrows.ticks < settings.arrows.shown;
    }
    this.bar.y = this.bar_top + lower;
    let turn = 360.0 * this.bar_tick / settings.bar.ticks;
    this.bar.opacity = settings.bar.opacity + settings.bar.pulse * turn.to_radians().cos();
    this.bar_tick = (this.bar_tick + 1) % settings.bar.ticks;
}
