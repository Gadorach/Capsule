// Words that jump into a screen, then swell and shrink as long as they stay.

// Sizes the piece of the words at a tick after they appear.
fn size_caption(actor, settings, tick) {
    if tick <= settings.jump {
        let share = sin(tick.to_float() / settings.jump * PI() / 2.0);
        actor.width = settings.start - settings.narrowing * share;
        actor.height = settings.top * share;
    } else {
        let wave = settings.wave * cos((tick - settings.jump) * settings.pulse);
        actor.width = 1.0 - wave;
        actor.height = 1.0 + wave;
    }
}
