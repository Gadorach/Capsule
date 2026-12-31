// Shows what the player gains, one thing after the other, then closes.
// The arguments give the `rewards`, which the player already owns.

fn start(screen) {
    let values = screen.values;
    this.rewards = screen.arguments.rewards;
    this.stage = new_rewards_scene(screen);
    screen.background(0.0, 0.0, 0.0);
    this.begin(screen);
}

fn becomes(state) {
    this.state = state;
    this.tick = 0;
}

// Prepares the next reward.
fn begin(screen) {
    let values = screen.values;
    let reward = this.rewards.shift();
    this.jingles = values.kinds[reward.kind].jingles;
    this.stage.rewards_build(screen, reward);
    screen.music(values.music);
    if "start" in this.jingles {
        screen.jingle(this.jingles.start);
    }
    screen.veil([0.0, 0.0, 0.0], 0.0);
    this.becomes("waiting");
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    switch this.state {
        "waiting" => if this.tick > values.ticks.wait {
            this.stage.rewards_open();
            this.becomes("playing");
        },
        "playing" => {
            this.play(screen, values);
            if this.stage.frame >= values.frames.still {
                this.becomes("still");
            }
        }
        "still" => {
            this.play(screen, values);
            if screen.pressed("confirm") {
                screen.fade_out([0.0, 0.0, 0.0], values.ticks.fade);
                screen.silence(values.ticks.fade);
                this.becomes("leaving");
            }
        }
        "leaving" => {
            this.play(screen, values);
            if this.tick < values.ticks.fade + values.ticks.rest {
                return;
            }
            if this.rewards.is_empty() {
                screen.close();
                this.becomes("over");
            } else {
                this.begin(screen);
            }
        }
    }
}

// Goes on by a frame, or faster when the player asks for it.
fn play(screen, values) {
    let frames = values.frames;
    let frame = this.stage.frame + 1.0;
    if screen.pressed("start") {
        if frame < frames.reveal {
            frame = frames.reveal;
            screen.jingle(this.jingles.reveal);
        } else {
            frame = max(frame, frames.still);
        }
    }
    if frame >= this.stage.layer.camera_length {
        frame = frames.still;
    }
    this.stage.rewards_move(frame.to_float());
}
