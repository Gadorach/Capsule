// The pictures come one after the other with their texts, and Start skips them.

fn start(screen) {
    let values = screen.values;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with("story");
    layer.sorted = false;
    this.parts = [];
    for part in values.parts {
        let actor = layer.actor("story", part.piece);
        if "fit" in part {
            actor.fit = part.fit;
        }
        actor.place(part.place[0], part.place[1], part.place[2]);
        let is_shown = "shown" in part;
        actor.opacity = if is_shown { 1.0 } else { 0.0 };
        this.parts.push(#{ actor: actor, is_shown: is_shown });
    }
    this.step = 0;
    this.wait = values.steps[0].wait;
    this.is_leaving = false;
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    for part in this.parts {
        let change = if part.is_shown { 1.0 } else { -1.0 };
        part.actor.opacity = min(max(part.actor.opacity + change / values.reveal, 0.0), 1.0);
    }
    if screen.is_fading {
        return;
    }
    if this.is_leaving {
        screen.open(values.next, screen.arguments);
        return;
    }
    if this.advance(screen, values) || screen.pressed("start") {
        this.is_leaving = true;
        screen.fade_out([0.0, 0.0, 0.0], values.fade);
        screen.silence(values.fade);
        screen.end_voices(values.fade);
    }
}

// Tells whether the last step is over.
fn advance(screen, values) {
    this.wait -= 1;
    if this.wait > 0 {
        return false;
    }
    let step = values.steps[this.step];
    if "voice" in step {
        screen.voice(values.speaker, step.voice);
    }
    if "show" in step {
        this.parts[step.show].is_shown = true;
    }
    if "hide" in step {
        this.parts[step.hide].is_shown = false;
    }
    this.step += 1;
    if this.step == values.steps.len() {
        return true;
    }
    this.wait = values.steps[this.step].wait;
    false
}
