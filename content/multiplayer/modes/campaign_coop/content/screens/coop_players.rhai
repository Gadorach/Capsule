// The players who fight together gather before a battle of the campaign, each of them with a force.
// The arguments are what the map of the campaign knows of the battle.
// `this` has the players by place: the one who leads the campaign comes first, the others follow their controllers.

fn start(screen) {
    let values = screen.values;
    screen.background(0.0, 0.0, 0.0);
    this.repeat = values.repeat;
    this.numbers = coop_order(screen);
    this.led_by = this.numbers[0];
    this.ports = [];
    for number in this.numbers {
        this.ports.push(screen.port(number));
    }
    this.is_alone = this.numbers.extract(1).all(|number| !screen.port(number).is_there);
    if this.is_alone {
        return;
    }
    this.brought = coop_brought(screen);
    this.quarters_begin(screen);
    let kept = screen.saved(values.memory);
    this.choices = [];
    for place in 0..this.numbers.len() {
        let choice = new_versus_choice(0);
        choice.state = "away";
        // The first player only shows the force that is already chosen.
        choice.file = min(place, 1);
        choice.force = 0;
        this.choices.push(choice);
        let key = this.numbers[place].to_string();
        let is_known = kept != () && key in kept;
        if is_known && place > 0 {
            this.choices[place].force = this.coop_force_index(kept[key]);
        }
        if place == 0 || is_known && this.ports[place].is_there {
            this.player_joins(screen, place);
        } else {
            this.quarter_opens(screen, place, "closed");
        }
    }
    this.next = ();
    screen.music(values.music);
    screen.fade_in([0.0, 0.0, 0.0], values.fades.arriving);
}

// The controllers, the one that leads the campaign being the first.
fn coop_order(screen) {
    let first = if "port" in screen.arguments { screen.arguments.port } else { 0 };
    let order = [first];
    for number in 0..4 {
        if number != first {
            order.push(number);
        }
    }
    order
}

fn update(screen) {
    let values = screen.values;
    if this.is_alone {
        screen.open(values.next, screen.arguments);
        return;
    }
    if this.next == () {
        if !screen.is_fading {
            for place in 0..this.choices.len() {
                this.player_update(screen, values, place);
            }
            if this.next == () && this.choices.all(|choice| choice.state in ["away", "ready"]) {
                this.leave(screen, "battle", values.fades.battle);
            }
        }
    } else if !screen.is_fading {
        this.open_next(screen, values);
        return;
    }
    this.quarters_draw(screen, screen.arguments.energy);
}

fn player_joins(screen, place) {
    if this.coop_is_taken(place) {
        this.coop_goes(place, 1);
    }
    this.quarter_opens(screen, place, "joined");
    this.choices[place].there = versus_doings();
    this.choices[place].accepted = versus_doings();
    this.choices[place].choice_becomes("force");
}

fn player_leaves(screen, place) {
    this.quarter_opens(screen, place, "closed");
    this.choices[place].state = "away";
}

fn player_update(screen, values, place) {
    if place == 0 {
        // The others go on once whoever leads the campaign has left.
        this.led_by = choosing_port(screen, this.led_by);
        this.ports[0] = screen.port(this.led_by);
    }
    let port = this.ports[place];
    let state = this.choices[place].state;
    if state == "away" {
        if port.is_there && (port.pressed("confirm") || port.pressed("start")) {
            screen.sound(values.sounds.accept);
            this.player_joins(screen, place);
        }
        return;
    }
    if place > 0 && !port.is_there {
        screen.sound(values.sounds.cancel);
        this.player_leaves(screen, place);
        return;
    }
    switch state {
        "force" => this.player_chooses(screen, values, place),
        "members" => if this.members_update(screen, values, place, place) {
            this.choices[place].choice_becomes("force");
        },
        "ready" => if port.pressed("cancel") {
            screen.sound(values.sounds.cancel);
            this.choices[place].state = "force";
            this.choices[place].doing_opens("force");
            this.choices[place].step = "choosing";
        },
    }
}

fn player_chooses(screen, values, place) {
    switch this.choices[place].step {
        "arriving" => this.choices[place].doing_arrives("force", values.forces.arriving),
        "opening" => if this.choices[place].waited() {
            this.choices[place].doing_opens("force");
            this.choices[place].step = "choosing";
        },
        "choosing" => {
            let port = this.ports[place];
            if place > 0 {
                this.coop_moves(screen, values.sounds, port, place);
            }
            let choice = this.choices[place];
            let answer = force_answer(port, choice.force, this.coop_paid(screen, place), ());
            answer_sounds(screen, values.sounds, answer);
            this.player_answers(screen, values, place, answer);
        }
        "leaving" => if this.choices[place].waited() {
            this.choices[place].accepted.force = false;
            this.choices[place].state = "ready";
        },
    }
}

fn player_answers(screen, values, place, answer) {
    switch answer {
        "accepted" => {
            this.character_speaks(screen, place);
            this.choices[place].doing_accepts("force");
            this.choices[place].waits("leaving", values.forces.leaving);
        }
        "cancelled" => if place == 0 {
            this.leave(screen, "campaign", values.fades.leaving);
        } else {
            this.player_leaves(screen, place);
        },
        "members" => {
            this.choices[place].doing_quits("force");
            this.choices[place].choice_becomes("members");
        }
    }
}

// A character says what it says when the player of the campaign chooses it.
fn character_speaks(screen, place) {
    let character = this.coop_character(place);
    if character != () {
        let clips = campaign_values(screen).voices[character];
        screen.voice(character, clips[screen.random(clips.len())]);
    }
}

fn leave(screen, next, ticks) {
    this.next = next;
    screen.fade_out([0.0, 0.0, 0.0], ticks);
    screen.silence(ticks);
}

// The battle is the one of the campaign, those who have joined having a view of it.
fn open_next(screen, values) {
    let request = screen.arguments;
    if this.next == "campaign" {
        screen.open(values.campaign, request.back);
        return;
    }
    let names = screen.definitions("tables").versus_names.rows;
    let kept = #{};
    request.port = this.numbers[0];
    request.partners = [];
    request.names = ["", "", "", ""];
    request.names[request.port] = request.name;
    for place in 1..this.numbers.len() {
        if this.choices[place].state != "ready" {
            continue;
        }
        let number = this.numbers[place];
        kept[number.to_string()] = this.coop_kept(place);
        request.names[number] = player_name(screen, names, number);
        let partner = #{ port: number, squad: this.coop_squad(screen, place) };
        let character = this.coop_character(place);
        if character != () {
            partner.commander = character;
        }
        request.partners.push(partner);
    }
    screen.keep(values.memory, kept);
    if request.partners.is_empty() {
        // Whoever holds a controller plays when nobody else does.
        for added in ["port", "partners", "names"] {
            request.remove(added);
        }
    }
    screen.open(values.next, request);
}
