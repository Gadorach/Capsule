// What the editor shows with the map: a mission, a scene or a commander.
// In the functions that change it, `this` is the screen of the campaign.
// The arguments have one of `mission`, `event` and `commander`, and may have the `scene` of the mission, the step `from`
// which it goes on, and the ticks of `reading` after which the words go away by themselves.

fn look_start(screen, values, arguments) {
    this.campaign.replay = ();
    if "reading" in arguments {
        this.scene.reading = arguments.reading;
    }
    if "commander" in arguments {
        this.look_at_commander(screen, values, arguments);
    } else if "event" in arguments {
        let event = screen.definitions("events")[arguments.event];
        let is_inside = "place" in event;
        if is_inside {
            this.look_from(event.place);
        }
        this.map.map_start(this.map_progress(screen), is_inside);
        this.look_at_steps(screen, event.steps, arguments.from);
    } else {
        this.look_at_mission(screen, values, arguments);
    }
}

// Stands at a place, which is open from now on.
fn look_from(place) {
    if !(place in this.campaign.open) {
        this.campaign.open.push(place);
    }
    this.campaign.place = place;
    this.campaign.previous = place;
    this.campaign.home = place;
}

// Shows one of the scenes of a mission or its panel, under its title until the battle is over.
fn look_at_mission(screen, values, arguments) {
    let mission = mission_named(screen, arguments.mission);
    this.campaign.missions[arguments.mission].is_open = true;
    this.campaign.missions[arguments.mission].is_done = false;
    this.look_from(mission.place);
    this.fill_board(screen);
    this.mission = arguments.mission;
    this.map.map_start(this.map_progress(screen), true);
    this.list.list_fill(this.board[mission.place], mission.place);
    this.list.list_choose(arguments.mission);
    if !(arguments.scene in ["after_win", "after_loss"]) {
        this.list.list_show_title();
    }
    switch arguments.scene {
        "before" => {
            this.start_mission(screen, arguments.mission);
            if this.state == "mission" {
                this.steps_skip(screen, arguments.from);
            }
        }
        "after_win" => this.look_at_steps(screen, mission.after_win, arguments.from),
        "after_loss" => this.look_at_steps(screen, mission.after_loss, arguments.from),
        _ => {
            this.music = values.opening_scene_music;
            this.start_briefing(screen);
        }
    }
}

fn look_at_steps(screen, steps, from) {
    this.steps_start(screen, steps);
    this.steps_skip(screen, from);
    this.becomes("looking");
}

// Shows a commander who talks, and the choice of who fights with the player.
fn look_at_commander(screen, values, arguments) {
    this.campaign.squads[arguments.commander] = arguments.squad;
    this.campaign.ally = commander_name(screen, arguments.commander);
    this.map.map_start(this.map_progress(screen), true);
    this.scene.is_aside = true;
    this.scene.scene_show(values.look.seat, this.scene.scene_figure_of(this.campaign.ally));
    this.partners.partners_open(screen, this.campaign.ally, this.partner_icons(screen));
    this.becomes("looking_at_commander");
}

// Goes on with the scene, then shows what it has changed on the map until it is over.
fn look_update(screen, values) {
    if this.state == "looking" && this.steps_update(screen) {
        this.scene.scene_dismiss();
        this.map.map_leave();
        this.becomes("looking_at_map");
    } else if this.state == "looking_at_map" {
        if this.map.state == "outside" {
            this.look_from_elsewhere();
        }
        if this.tick > values.look.map {
            screen.quit();
        }
    }
}

// The colour of a place is only seen while the player is not there.
fn look_from_elsewhere() {
    if !this.look_is_coloured(this.campaign.place) {
        return;
    }
    for place in this.campaign.open {
        if !this.look_is_coloured(place) {
            this.look_from(place);
            return;
        }
    }
}

fn look_is_coloured(place) {
    let key = place.to_string();
    key in this.campaign.looks && this.campaign.looks[key] != 0
}
