// What asks the players of a menu whether to leave.
// In the functions that change it, `this` is the question.

fn new_menu_question(layer, scene, settings) {
    let question = #{ settings: settings, parts: [], state: "away", frame: 0, growth: 0.0, turn: 0.0 };
    // Among those at the same depth, the first parts are over the others.
    let rows = settings.rows;
    rows.reverse();
    for part in rows {
        let place = [part.place[0], part.place[1], part.place[2] + settings.depth];
        let actor = put_plain(layer, scene, part.piece, place);
        actor.visible = false;
        question.parts.push(#{ actor: actor, x: place[0] });
    }
    question.parts.reverse();
    let plate = question.parts[0].actor;
    let place = [plate.x, plate.y, plate.z];
    plate.release();
    plate.place(place[0], place[1], place[2]);
    plate.play(0);
    plate.speed = 0.0;
    question
}

// Moves the question by one tick. The answers are 0 for yes and 1 for no.
fn question_draw(is_there, answer, is_accepted, tick) {
    let settings = this.settings;
    if is_there {
        this.state = "there";
        this.frame = min(this.frame + 1, settings.open);
        if this.frame >= settings.written {
            this.growth = min(this.growth + settings.growth, 1.0);
        }
    } else if this.state == "there" {
        this.state = "leaving";
        this.frame = settings.written;
    }
    if this.state == "leaving" {
        if this.growth > 0.0 {
            this.growth = max(this.growth - settings.growth, 0.0);
        } else {
            this.frame -= 1;
            if this.frame <= 0 {
                this.state = "away";
            }
        }
    }
    let is_shown = this.state != "away";
    for (part, index) in this.parts {
        part.actor.visible = is_shown;
        if !is_shown {
            continue;
        }
        if index == 0 {
            part.actor.frame = this.frame;
            continue;
        }
        part.actor.height = this.growth;
        if index == settings.wheel {
            this.turn = if this.growth >= 1.0 { this.turn - settings.turn } else { 0.0 };
            part.actor.turn_z = this.turn;
        }
        if index in settings.marks {
            part.actor.x = part.x + settings.step * answer;
        }
        if index >= settings.answers {
            let is_lit = is_accepted && tick / settings.blink_ticks % 2 == 1;
            part.actor.look = if index - settings.answers != answer {
                settings.other
            } else if is_lit {
                settings.lit
            } else {
                settings.chosen
            };
        }
    }
}
