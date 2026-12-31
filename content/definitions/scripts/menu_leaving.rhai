// What happens when the players leave a menu: a question when they would lose something, then the fade.
// In these functions, `this` is the whole screen.

// Asks whether to leave, then goes back to a step of the page that asks. The controllers of `ports` answer.
fn ask_to_leave(step, ports) {
    this.asker = #{ page: this.page, step: step, ports: ports };
    this.page = "leaving";
    this.step = "arriving";
}

// `next` is where the players go when they leave.
fn leaving_update(screen, values, has_something, next) {
    let question = this.question.settings;
    switch this.step {
        "arriving" => if has_something {
            this.asks = true;
            this.is_sure = false;
            this.answer = question.no;
            this.waits("going", question.ticks);
        } else {
            this.leaves(screen, values.fade, next);
        },
        "going" => if this.waited() {
            this.step = "choosing";
        },
        "choosing" => this.leaving_choose(screen, values.sounds, question),
        "answered" => if this.waited() {
            if this.asks {
                this.leaves(screen, values.fade, next);
            } else {
                this.page = this.asker.page;
                this.step = this.asker.step;
            }
        },
    }
}

fn leaving_choose(screen, sounds, question) {
    let ports = this.asker.ports;
    let presses = |button| ports.some(|port| port.pressed(button));
    if presses.call("left") || presses.call("right") {
        this.answer = question.no - this.answer;
        screen.sound(sounds.move);
    }
    if presses.call("cancel") {
        screen.sound(sounds.cancel);
        this.asks = false;
        this.waits("answered", question.ticks);
    } else if presses.call("confirm") || presses.call("start") {
        screen.sound(sounds.accept);
        this.asks = this.answer != question.no;
        this.is_sure = this.asks;
        this.waits("answered", if this.asks { question.sure_ticks } else { question.ticks });
    }
}

// Fades out, then opens another screen.
fn leaves(screen, ticks, next) {
    this.next = next;
    this.page = "gone";
    screen.fade_out([0.0, 0.0, 0.0], ticks);
    screen.silence(ticks);
}

// Opens the next screen once everything is dark, and tells whether it has.
fn leaving_ends(screen) {
    if screen.is_fading {
        return false;
    }
    screen.open(this.next.screen, if "arguments" in this.next { this.next.arguments } else { #{} });
    true
}
