// Scenes of the campaign: what each of their steps does.
// In the functions that change it, `this` is the screen of the campaign.

// Prepares a scene, whose steps start once the characters are ready.
fn steps_start(screen, steps) {
    this.steps = steps;
    this.step = 0;
    this.patience = screen.values.patience;
    this.asks = ();
    if steps.some(|step| step.act == "show") {
        this.scene.scene_view_place(this.campaign.place, this.campaign.time);
    }
}

// Goes to a step, those before it changing what they change without anybody talking.
fn steps_skip(screen, count) {
    while this.step < count {
        let step = this.steps[this.step];
        this.step += 1;
        if !this.steps_show(step) {
            this.steps_keep(screen, step);
        }
    }
}

// Goes on with the scene, and tells whether it is over.
fn steps_update(screen) {
    if this.patience > 0 {
        this.patience -= 1;
        return false;
    }
    if this.asks != () {
        if !this.steps_answer(screen) {
            return false;
        }
        this.asks = ();
    }
    if this.scene.scene_is_busy() {
        return false;
    }
    while this.step < this.steps.len() {
        let step = this.steps[this.step];
        this.step += 1;
        if this.steps_run(screen, step) {
            return false;
        }
    }
    true
}

// Does a step, and tells whether the next one waits.
fn steps_run(screen, step) {
    if this.steps_show(step) || this.steps_keep(screen, step) {
        return true;
    }
    switch step.act {
        "voice" => {
            screen.voice(step.speaker, step.clip);
            true
        }
        "say" => {
            if "builds_force" in step {
                this.campaign.builds_force = true;
            }
            this.scene.scene_say(step.seat, step.text);
            true
        }
        "tell" => {
            this.scene.scene_tell(step.text);
            true
        }
        "hush" => {
            this.scene.scene_hush(step.seat);
            true
        }
        "join" => {
            this.campaign.campaign_join(step.commander);
            this.scene.scene_tell(step.text);
            true
        }
        "ask_name" | "picture" | "ending" | "give_borg" | "give_part" | "power_up" => {
            // Nobody answers when the words go away by themselves.
            if this.scene.reading != () {
                return false;
            }
            this.asks = step;
            this.steps_ask(screen);
            true
        }
        _ => false,
    }
}

// Characters who come and go together, up to the first other step.
fn steps_show(step) {
    if !(step.act in ["show", "hide", "introduce"]) {
        return false;
    }
    let act = step.act;
    loop {
        switch act {
            "show" => this.scene.scene_show(step.seat, step.figure),
            "hide" => this.scene.scene_hide(step.seat),
            _ => this.scene.speakers[step.seat] = step.figure,
        }
        if this.step == this.steps.len() || this.steps[this.step].act != act {
            return true;
        }
        step = this.steps[this.step];
        this.step += 1;
    }
}

// Steps that only change what the player keeps, or the music. Never waits.
fn steps_keep(screen, step) {
    switch step.act {
        "map_music" => this.campaign.music = step.music,
        "scene_music" => this.music = step.music,
        "clear_place" => this.scene.scene_clear_view(),
        "open_place" => if !(step.place in this.campaign.open) {
            this.campaign.open.push(step.place);
        },
        "change_squad" => this.campaign.squads[step.commander] = step.squad,
        "dress_place" => this.campaign.looks[step.place.to_string()] = step.look,
        "shrink_place" => {
            this.campaign.looks[step.place.to_string()] = screen.values.map.shadow.dress;
            this.campaign.frames[step.place.to_string()] = step.frame;
        }
        "undress_place" => {
            this.campaign.looks[step.place.to_string()] = 0;
            this.campaign.frames[step.place.to_string()] = 0;
        }
        "limit_energy" => this.campaign.energy_limit = step.energy,
        // The limit only matters when the energy has already reached it.
        "raise_energy" => if this.campaign.energy < this.campaign.energy_limit {
            this.campaign.energy = max(this.campaign.energy, step.energy);
        },
        "add_energy" => {
            this.campaign.energy = min(this.campaign.energy + step.energy, this.campaign.energy_limit);
        }
        "close_event" => this.campaign.events[step.event].is_done = true,
    }
    false
}
