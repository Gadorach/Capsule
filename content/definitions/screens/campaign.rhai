// The campaign goes from the map to a mission, then to its battle, and comes back.
// `this` holds the campaign the player keeps, the parts of the screen, and what happens now.

fn start(screen) {
    let values = screen.values;
    let mode = if "mode" in screen.arguments { screen.arguments.mode } else { "continue" };
    let saved = screen.saved("campaign");
    // Whether another campaign begins, instead of the one the player keeps.
    this.is_beginning = saved == () || mode in ["new", "again"] || mode == "continue" && saved.is_over;
    this.campaign = this.campaign_begun(screen, values, mode, saved);
    let known = this.campaign.missions;
    let unknown = screen.definitions("missions").ids.filter(|id| !(id in known));
    this.campaign.campaign_complete(screen);
    if !this.is_beginning {
        // Those a mod brings may already be possible.
        this.campaign.campaign_open_missions(screen, unknown);
        this.campaign.campaign_welcome(screen);
    }
    // The time goes on from the menu that has opened the campaign, or from where the campaign was left.
    this.campaign.since = if "since" in screen.arguments { screen.arguments.since } else { min(this.campaign.since, screen.clock) };
    this.map = new_campaign_map(screen, values.map);
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with("story");
    layer.has_haze = false;
    layer.sorted = true;
    this.strips = new_campaign_strips(values.strips, layer);
    this.list = new_campaign_list(values.list, layer);
    this.panel = new_campaign_panel(values.panel, layer);
    this.partners = new_campaign_partners(values.partners, layer);
    this.scene = new_story_scene(values.scene, layer);
    // The controller of the player who has accepted the mission.
    this.port = 0;
    this.tell_name(screen);
    if this.campaign.campaign_owns_any(values.changed_figures.borg) {
        this.scene.figures = values.changed_figures.figures;
    }
    this.cover = new_campaign_cover(screen, values);
    this.pause = new_campaign_pause(values.pause, layer);
    if this.campaign.clears > 0 {
        let replay = this.campaign.replay;
        this.strips.strips_show_level(if replay == () { this.campaign.level } else { replay });
    }
    this.steps = [];
    this.step = 0;
    this.patience = 0;
    this.asks = ();
    this.mission = ();
    this.event = ();
    // What the last battle gives: the things to show, the one without a place, and whether a prize is to come.
    this.gains = #{ rewards: [], unplaced: (), gives_prize: false };
    this.page = ();
    // Music the scenes ask for, the one that plays, and the ticks before it starts.
    this.music = 0;
    this.heard = 0;
    this.silence = 0;
    this.tick = 0;
    this.state = "map";
    this.fill_board(screen);
    this.enter(screen, values);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
}

// The campaign the arguments ask for.
fn campaign_begun(screen, values, mode, saved) {
    let arguments = screen.arguments;
    if saved != () {
        // A campaign kept by another version of the game may lack some of what this one needs.
        saved.stock_complete(screen);
        saved.fill_with(new_campaign(screen, values.rules, saved.level, ()));
    }
    if this.is_beginning {
        if mode == "continue" && saved != () {
            return new_campaign(screen, values.rules, saved.level, saved);
        }
        let level = if "level" in arguments { arguments.level } else { 0 };
        let is_kept = mode == "again" || saved != () && !saved.is_begun;
        return new_campaign(screen, values.rules, level, if is_kept { saved });
    }
    if mode == "replay" {
        saved.replay = arguments.level;
        saved.awaits_garage = false;
    } else if mode == "continue" {
        saved.replay = ();
    }
    if saved.replay == () && !(saved.place in saved.open) {
        saved.place = values.rules.first_place;
        saved.previous = values.rules.first_place;
        saved.home = values.rules.first_place;
    }
    saved
}

// What happens first: the first mission of a new campaign, the end of a battle, or the map.
fn enter(screen, values) {
    let arguments = screen.arguments;
    let mode = if "mode" in arguments { arguments.mode } else { "continue" };
    if mode == "after" {
        this.mission = arguments.mission;
        // What was heard before the battle is heard again.
        if "music" in arguments {
            this.music = arguments.music;
        }
        this.map.map_start(this.map_progress(screen), true);
        this.finish_battle(screen, arguments);
    } else if mode == "back" {
        this.return_to_mission(screen, values, arguments);
    } else if mode == "look" {
        this.look_start(screen, values, arguments);
    } else if this.is_beginning {
        this.campaign.campaign_refresh(screen, false);
        this.fill_board(screen);
        this.map.map_start(this.map_progress(screen), true);
        this.list.list_fill(this.board[this.campaign.place], this.campaign.place);
        this.list.list_choose(values.first_mission);
        this.list.list_show_title();
        this.start_mission(screen, values.first_mission);
    } else {
        this.map.map_start(this.map_progress(screen), false);
        this.scene.scene_show(0, 0);
        this.becomes("choosing");
    }
}

// Gives the name of the player to the texts.
fn tell_name(screen) {
    let name = told_name(screen, this.campaign.name, this.port);
    this.scene.player_name = name;
    screen.variable(screen.values.player_variable, if name == () { "" } else { name });
}

fn becomes(state) {
    this.state = state;
    this.tick = 0;
}

fn fill_board(screen) {
    let settings = screen.values.map;
    this.board = this.campaign.campaign_board(screen, settings.places.len(), settings.chaos.arenas);
    this.map.board = this.board;
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    if this.state != "paused" {
        this.scene.scene_update(screen);
    }
    switch this.state {
        "choosing" => this.choose_event(screen, values),
        "map" => this.update_map(screen, values),
        "entering" => this.update_entering(screen),
        "list" => this.update_list(screen, values),
        "chosen" => this.update_chosen(screen),
        "leaving_list" => this.update_leaving_list(),
        "event" => this.update_event(screen),
        "mission" => if this.steps_update(screen) {
            this.start_briefing(screen);
        },
        "briefing" => this.update_briefing(screen, values),
        "partners" => this.update_partners(screen, values),
        "partners_back" => if this.panel.state == "open" {
            this.becomes("briefing");
        },
        "farewell" => if this.tick > values.farewell {
            this.leave_for_battle(screen, values);
        },
        "leaving" => if !screen.is_fading {
            this.open_battle(screen, values);
        },
        "rewarding" => {
            screen.veil([0.0, 0.0, 0.0], 1.0);
            screen.visit(values.rewards, #{ rewards: this.gains.rewards });
            this.becomes(if this.gains.unplaced == () { "rewarded" } else { "full" });
        }
        "full" => {
            this.keep_campaign(screen);
            screen.visit(values.full_stock, #{
                kind: if this.gains.unplaced.kind == "part" { "parts" } else { "borgs" },
                limit: this.energy(values),
            });
            this.becomes("made_room");
        }
        "made_room" => {
            this.campaign = screen.saved("campaign");
            this.place_reward(screen);
        }
        "rewarded" => {
            screen.fade_in([0.0, 0.0, 0.0], values.fade);
            // The screens of the rewards have their own music.
            this.heard = 0;
            this.follow_battle(screen);
        }
        "looking" | "looking_at_map" | "looking_at_commander" => this.look_update(screen, values),
        "after" => if this.steps_update(screen) {
            this.end_battle(screen);
        },
        "paused" => this.update_pause(screen, values),
        "leaving_map" => if !screen.is_fading {
            screen.open(this.next, this.next_arguments);
        },
    }
    this.draw(screen, values);
}

fn draw(screen, values) {
    let progress = this.map_progress(screen);
    let words = values.strips.name;
    let name = if this.list.state in ["rising", "titled"] {
        ()
    } else if this.map.state in ["entering", "inside"] && progress.arena != () {
        if is_numbered(progress.arena) {
            words.arenas[progress.arena]
        } else {
            screen.translate(screen.definitions("stages")[progress.arena].name)
        }
    } else {
        words.places[this.campaign.place]
    };
    this.strips.strips_update(name, this.energy(values), this.page, this.builds_force(), this.campaign.awaits_garage);
    this.map.map_update(screen, progress);
    this.list.list_update();
    this.panel.panel_update();
    this.partners.partners_update();
    if !(this.state in ["rewarding", "full", "made_room"]) {
        this.play_music(screen, values);
    }
}

// The music that plays goes away before the one that is asked for starts.
fn play_music(screen, values) {
    if this.silence > 0 {
        this.silence -= 1;
        if this.silence == 0 && this.heard != 0 {
            screen.music(this.heard);
        }
    } else if this.heard != this.music {
        this.silence = if this.heard == 0 { 1 } else { values.music_fade };
        screen.silence(this.silence);
        this.heard = this.music;
    }
}

// What the map shows of the campaign, with the arena of the mission the player looks at.
fn map_progress(screen) {
    let progress = this.campaign.campaign_progress();
    let mission = if this.mission != () {
        this.mission
    } else if this.list.state != "away" {
        this.list.list_mission()
    } else {
        this.first_mission(this.campaign.place)
    };
    progress.arena = if mission != () { mission_named(screen, mission).arena };
    progress
}

fn first_mission(place) {
    let missions = this.board[place].missions;
    if !missions.is_empty() { missions[0] }
}

fn map_music(values) {
    if this.campaign.replay == () { this.campaign.music } else { values.rules.replay_music }
}

// Energy a force of the player can take.
fn energy(values) {
    if this.campaign.replay == () { this.campaign.energy } else { values.strips.energy.replay }
}

fn builds_force() {
    this.campaign.builds_force || this.campaign.replay != ()
}

// A scene that waits for nothing starts at once, otherwise the player chooses.
fn choose_event(screen, values) {
    this.fill_board(screen);
    let event = if this.campaign.replay == () { this.campaign.next_event };
    if event == () {
        this.music = this.map_music(values);
        this.page = "map";
        this.becomes("map");
    } else {
        this.start_event(screen, event);
    }
}

fn update_map(screen, values) {
    if this.map.state != "outside" {
        return;
    }
    if screen.pressed("confirm") {
        this.enter_place(screen, values);
        return;
    }
    if screen.pressed("start") {
        this.pause.pause_open();
        screen.sound(values.sounds.accept);
        this.becomes("paused");
        return;
    }
    if screen.pressed("extra") && this.builds_force() {
        screen.sound(values.sounds.accept);
        let arguments = this.force_arguments(values);
        this.campaign.awaits_garage = false;
        this.leave(screen, values.force, arguments);
        return;
    }
    // The ways of a place are in this order.
    for (way, direction) in ["down", "up", "right", "left"] {
        if screen.pressed(way) {
            let place = this.map.map_next_place(this.campaign.campaign_progress(), direction);
            if place != () {
                this.campaign.previous = this.campaign.place;
                this.campaign.place = place;
                screen.sound(values.sounds.move);
                return;
            }
        }
    }
}

// Goes to what waits at the place: a scene first, then its missions.
fn enter_place(screen, values) {
    let place = this.campaign.place;
    let waiting = if this.campaign.replay == () { this.campaign.waiting };
    if waiting != () && waiting.place == place {
        this.event = waiting.event;
    } else if this.board[place].missions.is_empty() {
        screen.sound(values.sounds.refuse);
        return;
    } else {
        this.event = ();
    }
    this.map.map_enter();
    this.page = ();
    this.campaign.home = place;
    screen.sound(values.sounds.accept);
    this.becomes("entering");
}

fn update_entering(screen) {
    if this.map.state != "inside" {
        return;
    }
    if this.event != () {
        this.start_event(screen, this.event);
        return;
    }
    let place = this.campaign.place;
    this.fill_board(screen);
    this.list.list_fill(this.board[place], place);
    this.list.list_open();
    this.page = "list";
    this.becomes("list");
}

fn update_list(screen, values) {
    if this.list.state != "there" {
        return;
    }
    if screen.pressed("confirm") {
        this.list.list_go("chosen");
        screen.sound(values.sounds.accept);
        this.becomes("chosen");
    } else if screen.pressed("cancel") {
        this.list.list_go("leaving");
        this.map.map_leave();
        this.page = "map";
        screen.sound(values.sounds.cancel);
        this.becomes("leaving_list");
    } else if this.list.list_move(screen) {
        screen.sound(values.sounds.move);
    }
}

fn update_chosen(screen) {
    if this.list.state == "titled" {
        this.start_mission(screen, this.list.list_mission());
    }
}

fn update_leaving_list() {
    if this.list.state == "away" {
        this.becomes("map");
    }
}

// A scene of the map, once the camera is still.
fn start_event(screen, event) {
    this.event = event;
    this.page = ();
    this.steps_start(screen, screen.definitions("events")[event].steps);
    this.becomes("event");
}

fn update_event(screen) {
    if this.map.state in ["entering", "leaving"] || !this.steps_update(screen) {
        return;
    }
    this.scene.scene_dismiss();
    this.campaign.events[this.event].is_done = true;
    this.campaign.campaign_refresh(screen, false);
    if this.campaign.next_event != () {
        this.start_event(screen, this.campaign.next_event);
        return;
    }
    this.map.map_leave();
    this.becomes("choosing");
}

// The scene of a mission comes first, except when it is played again.
fn start_mission(screen, mission) {
    this.mission = mission;
    let steps = mission_named(screen, mission).before;
    if this.campaign.replay != () || steps.is_empty() {
        this.start_briefing(screen);
        return;
    }
    this.music = screen.values.opening_scene_music;
    this.page = ();
    this.steps_start(screen, steps);
    this.becomes("mission");
}

fn start_briefing(screen) {
    let mission = mission_named(screen, this.mission);
    let rules = screen.values.rules;
    this.scene.scene_dismiss();
    this.scene.is_aside = false;
    this.scene.scene_show(0, 0);
    if mission.ally != 0 {
        this.campaign.ally = mission.ally;
    }
    if this.campaign.ally == 0 {
        this.campaign.ally = rules.first_ally;
    }
    if mission.sides == screen.values.panel.free_sides {
        this.campaign.ally = this.campaign.campaign_next_partner(screen, rules, mission, this.campaign.ally, 0);
    }
    this.panel.panel_open(screen, mission, if this.is_free(screen) { this.campaign.ally } else { mission.ally }, false);
    this.page = "list";
    this.becomes("briefing");
}

// Whether the player chooses who fights on the same side.
fn is_free(screen) {
    mission_named(screen, this.mission).sides == screen.values.panel.free_sides
}

fn update_briefing(screen, values) {
    if this.panel.state != "open" {
        this.tick = 0;
        return;
    }
    if this.tick <= values.reading {
        return;
    }
    if screen.pressed("confirm") {
        screen.sound(values.sounds.accept);
        this.port = accepting_port(screen);
        if this.is_free(screen) {
            this.panel.panel_go("going");
            this.scene.is_aside = true;
            this.partners.partners_open(screen, this.campaign.ally, this.partner_icons(screen));
            this.panel.panel_show_ally(screen, this.campaign.ally);
            this.becomes("partners");
        } else {
            this.leave_for_battle(screen, values);
        }
    } else if screen.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.panel.panel_close();
        this.list.list_go("returning");
        this.mission = ();
        this.music = this.map_music(values);
        this.becomes("list");
    }
}

// Pictures of the borgs of the commander who is shown.
fn partner_icons(screen) {
    let borgs = screen.definitions("borgs");
    let icons = [];
    for borg in this.campaign.campaign_squad_of(screen, this.campaign.ally) {
        if borgs.contains(borg) && "icon" in borgs[borg] {
            icons.push(borgs[borg].icon);
        }
    }
    icons
}

fn update_partners(screen, values) {
    if this.panel.state != "aside" || !this.partners.partners_are_ready() {
        return;
    }
    let mission = mission_named(screen, this.mission);
    if screen.pressed("confirm") {
        screen.sound(values.sounds.accept);
        this.port = accepting_port(screen);
        this.partners.partners_choose();
        if this.campaign.ally != 0 && is_numbered(this.campaign.ally) {
            let clips = values.voices[this.campaign.ally];
            screen.voice(this.campaign.ally, clips[screen.random(clips.len())]);
        }
        this.becomes("farewell");
        return;
    }
    if screen.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.partners.partners_close();
        this.scene.is_aside = false;
        this.panel.panel_go("coming");
        this.becomes("partners_back");
        return;
    }
    let way = if screen.repeated("right") { 1 } else if screen.repeated("left") { -1 } else { 0 };
    if way == 0 {
        return;
    }
    let ally = this.campaign.campaign_next_partner(screen, values.rules, mission, this.campaign.ally, way);
    if ally != this.campaign.ally {
        this.campaign.ally = ally;
        this.partners.partners_show(screen, ally, this.partner_icons(screen));
        this.panel.panel_show_ally(screen, ally);
        screen.sound(values.sounds.move);
    }
}

fn leave_for_battle(screen, values) {
    screen.fade_out([0.0, 0.0, 0.0], values.fade);
    screen.silence(values.fade);
    this.becomes("leaving");
}

fn open_battle(screen, values) {
    let mission = mission_named(screen, this.mission);
    let ally = if this.is_free(screen) { this.campaign.ally } else { mission.ally };
    let is_replay = this.campaign.replay != ();
    let is_built = this.builds_force();
    this.keep_campaign(screen);
    let battle = #{
        mission: this.mission,
        level: if is_replay { this.campaign.replay } else { this.campaign.level },
        time: this.campaign.time,
        name: told_name(screen, this.campaign.name, this.port) ?? "",
        // The one who leads fights alone as long as the player makes no force.
        squad: if is_built { [] } else { [this.campaign.campaign_leader(values.rules)] },
        ally: ally,
        ally_skill: mission.ally_skill,
        ally_squad: if "ally_squad" in mission { mission.ally_squad } else { this.campaign.campaign_squad_of(screen, ally) },
        mode: if is_replay { "replay" } else { "play" },
        port: this.port,
        // Energy a force can take, and how to come back without any battle.
        energy: if mission.budget >= 0 { mission.budget } else { this.energy(values) },
        back: #{ mode: "back", mission: this.mission, music: this.music },
    };
    screen.open(if is_built { values.force_choice } else { values.battle }, battle);
}

// Comes back to a mission when the player does not fight, where the player was.
fn return_to_mission(screen, values, arguments) {
    let place = this.campaign.place;
    this.mission = arguments.mission;
    this.map.map_start(this.map_progress(screen), true);
    this.list.list_fill(this.board[place], place);
    this.list.list_choose(arguments.mission);
    this.list.list_show_title();
    this.music = arguments.music;
    this.start_briefing(screen);
    if this.is_free(screen) {
        this.scene.is_aside = true;
        this.panel.panel_open(screen, mission_named(screen, this.mission), this.campaign.ally, true);
        this.panel.panel_show_ally(screen, this.campaign.ally);
        this.partners.partners_open(screen, this.campaign.ally, this.partner_icons(screen));
        this.becomes("partners");
    }
}

// Counts the battle, then gives what it has brought. A defeat only brings experience.
fn finish_battle(screen, result) {
    let rules = screen.values.rules;
    if this.campaign.replay == () {
        this.campaign.campaign_finish_battle(screen, rules, this.mission, result.is_won);
        this.campaign.records.records_battle(result.is_won, result.beside, result.against);
    }
    this.campaign.campaign_learn(screen, rules, result.fought, result.is_won);
    this.campaign.campaign_suffer(screen, result.hurt);
    for unit in result.seen {
        this.campaign.stock_see(screen, unit.borg, unit.colour);
    }
    if result.is_won {
        this.campaign.campaign_count_defeats(screen, rules, result.defeated);
        let gives_prize = this.campaign.replay == () && this.mission in rules.prize_missions;
        this.gain(screen, gives_prize);
        return;
    }
    this.becomes("rewarded");
}

// Gives what the battle has brought, up to the first thing without a place.
fn gain(screen, gives_prize) {
    this.gains = this.campaign.campaign_win_rewards(screen, gives_prize);
    this.becomes(if this.gains.rewards.is_empty() { "rewarded" } else { "rewarding" });
}

// Gives the thing that had no place, which is lost when the player has made none, then what follows.
fn place_reward(screen) {
    let reward = this.gains.unplaced;
    let made = this.campaign.campaign_gain(screen, reward).filter(|gained| gained.kind == "combined");
    this.gain(screen, this.gains.gives_prize);
    if !made.is_empty() {
        this.gains.rewards = made + this.gains.rewards;
        this.becomes("rewarding");
    }
}

// Plays the scene that follows the battle, if there is one.
fn follow_battle(screen) {
    let mission = mission_named(screen, this.mission);
    let steps = if screen.arguments.is_won { mission.after_win } else { mission.after_loss };
    if this.campaign.replay != () || steps.is_empty() {
        this.end_battle(screen);
        return;
    }
    this.steps_start(screen, steps);
    this.becomes("after");
}

fn end_battle(screen) {
    this.scene.scene_dismiss();
    this.scene.scene_show(0, 0);
    this.map.map_leave();
    this.mission = ();
    this.campaign.time = (this.campaign.time + 1) % screen.values.times;
    let end = this.campaign.campaign_stops(screen);
    if end == () {
        this.becomes("choosing");
    } else {
        this.leave(screen, end.screen, end.arguments);
    }
}

fn update_pause(screen, values) {
    let answer = this.pause.pause_update(screen, values.sounds);
    if answer == () {
        return;
    }
    this.pause.pause_close();
    let act = values.pause.choices[answer].act;
    if act != "back" {
        this.keep_campaign(screen);
        screen.save();
    }
    if act == "leave" {
        this.leave(screen, values.title, #{});
    } else {
        this.becomes("map");
    }
}

// What the garage needs: the energy a force can take, whether the player has to learn, and how to come back.
fn force_arguments(values) {
    let replay = this.campaign.replay;
    let is_replay = replay != ();
    #{
        limit: this.energy(values),
        is_first: this.campaign.awaits_garage && this.campaign.clears == 0,
        back: #{
            screen: values.campaign,
            arguments: if is_replay { #{ mode: "replay", level: replay } } else { #{ mode: "continue" } },
        },
    }
}

// Keeps the campaign for the other screens, with the time the player has spent in it. What is played again takes none.
fn keep_campaign(screen) {
    if this.campaign.replay == () {
        this.campaign.records.ticks += screen.clock - this.campaign.since;
    }
    this.campaign.since = screen.clock;
    screen.keep("campaign", this.campaign);
}

// Goes to another screen, which finds the campaign as it is.
fn leave(screen, next, arguments) {
    this.keep_campaign(screen);
    this.next = next;
    this.next_arguments = arguments;
    screen.fade_out([0.0, 0.0, 0.0], screen.values.fade);
    screen.silence(screen.values.fade);
    this.becomes("leaving_map");
}
