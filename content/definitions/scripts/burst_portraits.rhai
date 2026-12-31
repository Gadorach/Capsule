// The portraits that cross the screen when the team of the first player shows its burst, or two of its units that
// become one: the player calls, then one of the others answers.
// In the functions that change it, `this` is the portraits, or one of them.

fn new_burst_portraits(screen) {
    let tables = screen.definitions("tables");
    #{
        settings: tables.burst_portraits,
        // The way of the player and the one of who answers, then the same two when the player is alone.
        ways: tables.burst_slides.rows,
        layer: screen.layer(),
        team: (),
        slides: [],
    }
}

fn portraits_update(screen) {
    // They cross the whole picture, even a wider one than the original.
    let spread = screen.spread[0];
    if this.team != screen.battle.shown_team {
        this.team = screen.battle.shown_team;
        this.portraits_clear();
        let player = screen.battle.seats[0].unit;
        if screen.battle.units[player].team == this.team {
            this.portraits_start(screen, player);
        }
    }
    let kept = [];
    for slide in this.slides {
        let was_waiting = slide.state == "waiting";
        if slide.slide_move(this.settings, spread) {
            kept.push(slide);
        } else {
            this.layer.remove(slide.actor);
        }
        if slide.answers && was_waiting && slide.state == "leaving" {
            screen.say(slide.unit, "burst_answer");
        }
    }
    this.slides = kept;
}

fn portraits_clear() {
    for slide in this.slides {
        this.layer.remove(slide.actor);
    }
    this.slides = [];
}

// The player calls the first of the others, and the first who has a portrait answers.
fn portraits_start(screen, player) {
    let count = this.settings.pictures.len();
    let friends = [];
    for (unit, position) in screen.battle.units {
        if position != player && unit.team == this.team && unit.is_there {
            friends.push(#{ unit: position, number: face_number(screen, unit) });
        }
    }
    let own = face_number(screen, screen.battle.units[player]);
    if own == () {
        // The machine plays for the first player.
        own = this.settings.player;
    }
    if friends.is_empty() {
        screen.say(player, "burst");
        this.portraits_add(player, own, 2);
        return;
    }
    let called = friends[0].number;
    if called != () && called < count {
        screen.say(player, "partner_burst", called);
    }
    this.portraits_add(player, own, 0);
    for friend in friends {
        if friend.number != () && friend.number > 0 && friend.number < count {
            this.portraits_add(friend.unit, friend.number, 1);
            return;
        }
    }
}

// Adds the portrait of who leads a unit, that comes from where those of the other way go.
fn portraits_add(unit, number, rank) {
    let answers = rank % 2 == 1;
    let way = this.ways[rank];
    let from = this.ways[if answers { rank - 1 } else { rank + 1 }].last;
    let actor = this.layer.picture(this.settings.pictures[number], this.settings.area);
    actor.width = this.settings.stretch;
    this.slides.push(#{
        unit: unit,
        answers: answers,
        way: way,
        actor: actor,
        x: from,
        speed: way.speed,
        state: "arriving",
        ticks: 0,
    });
}

// Moves a portrait by one tick. Tells whether it is still there.
fn slide_move(settings, spread) {
    this.x += this.speed;
    if this.state == "waiting" {
        this.ticks -= 1;
        if this.ticks <= 0 {
            this.state = "leaving";
            this.speed = this.way.speed;
        }
    } else {
        let is_arriving = this.state == "arriving";
        let aim = if is_arriving { this.way.first } else { this.way.last };
        let has_passed = if this.speed > 0.0 { this.x >= aim } else { this.x <= aim };
        if has_passed && !is_arriving {
            return false;
        }
        if has_passed {
            this.state = "waiting";
            this.ticks = settings.ticks;
            this.speed = this.way.drift;
        }
        this.speed += this.way.acceleration;
    }
    this.actor.x = (this.x + settings.shift) * spread;
    true
}
