// The pages of a menu, and what the players do with their buttons.
// In these functions, `this` is the whole screen: `page` is the page the players are on, `step` what happens there.
// A page `is_there`, then it `is_active` until its choice `is_accepted`.

fn menu_pages(names) {
    let pages = #{};
    for name in names {
        pages[name] = #{ is_there: false, is_active: false, is_accepted: false };
    }
    pages
}

fn page_opens(page) {
    this.pages[page].is_active = true;
    this.pages[page].is_accepted = false;
    this.step = "choosing";
}

fn page_accepts(page) {
    this.pages[page].is_active = false;
    this.pages[page].is_accepted = true;
}

fn page_goes(from, to) {
    if from != () {
        this.pages[from].is_there = false;
    }
    this.page = to;
    this.step = "arriving";
}

fn waits(step, ticks) {
    this.step = step;
    this.timer = ticks;
}

fn waited() {
    this.timer -= 1;
    this.timer <= 0
}

// What a controller asks for, a button that stays down counting again and again when it is `repeated`.
fn asked(port, button, how, repeat) {
    switch how {
        "held" => port.held(button),
        "repeated" => port.repeated(button, repeat.delay, repeat.interval),
        _ => port.pressed(button),
    }
}

// The way a button that is down goes, or nowhere.
fn held_step(port, less, more) {
    if port.held(less) { -1 } else if port.held(more) { 1 } else { 0 }
}

fn repeated_step(port, less, more, repeat) {
    if port.repeated(less, repeat.delay, repeat.interval) {
        -1
    } else if port.repeated(more, repeat.delay, repeat.interval) {
        1
    } else {
        0
    }
}
