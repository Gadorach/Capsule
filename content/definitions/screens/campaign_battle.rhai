// Leads a battle of the campaign, and keeps what the campaign wants to know of it.

fn start(screen) {
    let values = screen.values;
    let mission = mission_named(screen, screen.arguments.mission);
    let about = #{
        objective: values.objectives[mission.battle.objective],
        speakers: battle_speakers(screen, values.speakers),
        faces: values.faces,
        shows_bursts: true,
        last_words: values.last_words,
    };
    if screen.arguments.contains("names") {
        about.names = screen.arguments.names;
    }
    this.lead = new_battle_lead(screen, about);
    this.defeated = [];
    this.seen = [];
    // Numbers of the commanders who have fought, on the side of the player then on the other one.
    this.commanders = [[], []];
    if screen.arguments.ally != 0 {
        this.commanders[0].push(screen.arguments.ally);
    }
    for unit in screen.battle.units {
        this.remember_seen(unit);
        this.remember_commander(screen, unit);
    }
    // What the player is taught before the battle, or nothing.
    this.lesson = if !mission.dialogue.is_empty() { new_lesson(screen, mission.dialogue) };

    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    if mission.battle.contains("music") {
        screen.music(mission.battle.music);
    }
}

fn update(screen) {
    if screen.runs_battle {
        this.remember_defeats(screen);
        for event in screen.battle.events {
            if event.kind == "arrived" || event.kind == "fused" {
                this.remember_seen(screen.battle.units[event.unit]);
                this.remember_commander(screen, screen.battle.units[event.unit]);
            }
        }
        this.hear_events(screen, screen.battle.events);
    }
    screen.forgets_presses = false;
    if this.lesson != () {
        this.teach(screen);
    }
    this.lead.lead_update(screen);
    if this.lead.state == "done" {
        screen.open(screen.values.next, this.result(screen.arguments, screen.battle));
    }
}

// Goes on with what the player is taught, the battle standing still meanwhile.
fn teach(screen) {
    let stood_still = this.lesson.stops;
    let is_over = this.lesson.lesson_update(screen);
    screen.runs_battle = !this.lesson.stops;
    // What is still held once the player has read does nothing.
    screen.forgets_presses = stood_still && screen.runs_battle;
    if is_over {
        this.lesson = ();
    }
}

// The commanders who speak after the battle: the player and an ally, then some of the other side.
fn battle_speakers(screen, limits) {
    let ours = screen.battle.units[screen.battle.seats[0].unit].team;
    let speakers = #{ ours: [0], theirs: [] };
    for unit in screen.battle.units {
        if unit.commander == () {
            continue;
        }
        let number = shown_as(screen, unit.commander);
        if number == () || number < limits.first || number > limits.last {
            continue;
        }
        if unit.team == ours {
            speakers.ours.push(number);
        } else if speakers.theirs.len() < limits.others {
            speakers.theirs.push(number);
        }
    }
    speakers
}

// What is heard besides the units: the voices of the waves, and other musics.
fn hear_events(screen, events) {
    for event in events {
        switch event.kind {
            "spoke" => face_speak(screen, commander_name(screen, event.commander), event),
            "music_changed" => {
                screen.music(event.number, screen.values.music_fade);
            }
            "music_called" => screen.music(drawn_music(screen, event.list), event.fade_ticks),
        }
    }
}

// Keeps every borg of the battle, whatever its team.
fn remember_seen(unit) {
    let borg = unit.base_borg;
    let colour = unit.colour;
    if !this.seen.some(|seen| seen.borg == borg && seen.colour == colour) {
        this.seen.push(#{ borg: borg, colour: colour });
    }
}

// Keeps the commander who leads a unit, among those who are characters of the story.
fn remember_commander(screen, unit) {
    if unit.commander == () {
        return;
    }
    let limits = screen.values.speakers;
    let number = shown_as(screen, unit.commander);
    if number != () && number >= limits.first && number <= limits.last && !this.commanders[unit.team].contains(number) {
        this.commanders[unit.team].push(number);
    }
}

// Keeps the borgs of the other team the player has defeated.
fn remember_defeats(screen) {
    for unit in defeated_by(screen, screen.battle.seats[0].unit) {
        let made_of = screen.values.made_of;
        let borgs = if made_of.contains(unit.borg) { made_of[unit.borg] } else { [unit.borg] };
        for borg in borgs {
            this.count_defeat(borg, unit.colour);
        }
    }
}

fn count_defeat(borg, colour) {
    for position in 0..this.defeated.len() {
        if this.defeated[position].borg == borg && this.defeated[position].colour == colour {
            this.defeated[position].count += 1;
            return;
        }
    }
    this.defeated.push(#{ borg: borg, colour: colour, count: 1 });
}

// What the map of the campaign is told: who has fought, and whose defeat counts when the player wins.
fn result(request, report) {
    let is_won = report.winner == 0;
    let result = #{
        mode: "after",
        mission: request.mission,
        is_won: is_won,
        ally: request.ally,
        fought: report.units[report.seats[0].unit].fought.map(|member| request.squad[member].number),
        hurt: squad_hurt(request.squad, report.units[report.seats[0].unit].squad_health),
        defeated: if is_won { this.defeated } else { [] },
        seen: this.seen,
        beside: this.commanders[0],
        against: this.commanders[1],
    };
    // The map goes on with the music it had.
    if request.contains("back") {
        result.music = request.back.music;
    }
    result
}

// The borgs of a squad that are not as they were given, with the hit points they have left.
fn squad_hurt(squad, left) {
    let hurt = [];
    for (health, member) in left {
        if health != () {
            hurt.push(#{ number: squad[member].number, health: health.ceiling().to_int() });
        }
    }
    hurt
}
