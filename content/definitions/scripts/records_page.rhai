// The pages of the records, whose parts slide one after the other.

// How far from its place a part is, from none to the whole way, or nothing when it does not show.
// The page is `arriving`, `there`, `leaving` or `gone`.
// The part starts to move when the page has been in its state for `wait` ticks.
fn page_share(state, tick, wait, ticks) {
    let step = tick - wait + 1;
    switch state {
        "arriving" => if step < 1 { () } else { 1.0 - eased(step, ticks) },
        "there" => 0.0,
        "leaving" => if step < 1 { 0.0 } else if step > ticks { () } else { eased(step, ticks) },
        "gone" => (),
    }
}

fn page_go(state) {
    this.state = state;
    this.tick = 0;
}

// The digits of a number, from the last one, at a place of the page.
fn page_digits(layer, values, number, gap, depth) {
    let digits = [];
    for place in 0..number.digits {
        let x = number.place[0] - gap * place;
        digits.push(put(layer, values.scene, values.digit, [x, number.place[1], depth]));
    }
    digits
}

// Shows a number, or the greatest one its digits can tell.
fn page_number(digits, number) {
    let most = 1;
    for digit in digits {
        most *= 10;
    }
    show_number(digits, min(number, most - 1));
}
