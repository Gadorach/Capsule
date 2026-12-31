// The bracket of a tournament as it is drawn: the first teams on both sides, and lines that go to the middle.

fn new_mode_tree(screen, layer, run, settings) {
    let bracket = run.bracket;
    let borgs = screen.definitions("borgs");
    let first = bracket.rounds[0];
    let half = first.len() / 2;
    for (team, seat) in first {
        let side = if seat < half { -1.0 } else { 1.0 };
        let height = settings.top - settings.step * (seat % half);
        let known = bracket.teams[team];
        let name = put_words(layer, known.name, settings.name + #{ place: [0.0, height, settings.depth] });
        // The names start beside the pictures on the left, and end there on the right.
        let width = name.size * layer.letter_width(settings.name.style, known.name);
        name.x = if side < 0.0 { -settings.name.side } else { settings.name.side - width };
        let colour = if is_out(bracket, team) {
            settings.colours.out
        } else if known.player != () {
            settings.players[run.players[known.player].port]
        } else {
            settings.colours.commander
        };
        name.paint(colour[0], colour[1], colour[2]);
        let icon = layer.picture(borgs[known.shown].icon);
        icon.place(side * settings.icon.side, height - settings.icon.drop, settings.depth);
        icon.width = settings.icon.size;
        icon.height = settings.icon.size;
        if is_out(bracket, team) {
            icon.paint(colour[0], colour[1], colour[2]);
        }
    }
    for round in 0..settings.sides.len() {
        put_round(layer, bracket, round, settings);
    }
    if bracket.winners.is_empty() {
        put_words(layer, bracket.teams[champion_of(bracket)].name, settings.champion);
    }
}

fn champion_of(bracket) {
    bracket.rounds[bracket.rounds.len() - 1][0]
}

// Whether a team has lost.
fn is_out(bracket, team) {
    for (seats, round) in bracket.rounds {
        for (other, seat) in seats {
            if other == team {
                let winner = winner_of(bracket, round, seat / 2);
                if winner != () && winner != team {
                    return true;
                }
            }
        }
    }
    false
}

// The team that has won a match of a round, or nothing when it is still to come.
fn winner_of(bracket, round, number) {
    if round + 1 < bracket.rounds.len() {
        bracket.rounds[round + 1][number]
    } else if round + 1 == bracket.rounds.len() && number < bracket.winners.len() {
        bracket.winners[number]
    }
}

// The lines from the teams of a round to the next one, lit for those who have won.
fn put_round(layer, bracket, round, settings) {
    let count = bracket.rounds[0].len() >> round;
    let half = count / 2;
    let is_known = round < bracket.rounds.len();
    // Lines that are lit are over the others.
    for is_lit in [false, true] {
        for seat in 0..count {
            let winner = winner_of(bracket, round, seat / 2);
            let has_won = is_known && winner != () && bracket.rounds[round][seat] == winner;
            if has_won != is_lit {
                continue;
            }
            let side = if seat < half { -1.0 } else { 1.0 };
            let colour = if is_lit { settings.won } else { settings.waiting };
            let start = settings.sides[round];
            let end = if round + 1 < settings.sides.len() { settings.sides[round + 1] } else { 0.0 };
            let height = seat_height(settings, round, seat % half);
            put_line(layer, settings, [side * start, height], [side * end, height], colour);
            // The two teams of the last match are on the same line.
            if half > 1 {
                put_line(layer, settings, [side * end, height], [side * end, seat_height(settings, round + 1, seat % half / 2)], colour);
            }
        }
    }
}

// The height of a seat of a round, which is in the middle of the two before it.
fn seat_height(settings, round, seat) {
    let width = 1 << round;
    settings.top - settings.step * (seat * width + (width - 1) / 2.0)
}

// A plain square is placed by its upper left corner.
fn put_line(layer, settings, from, to, colour) {
    let line = layer.plain();
    let half = settings.line / 2.0;
    line.place(min(from[0], to[0]) - half, max(from[1], to[1]) + half, settings.depth);
    line.width = (to[0] - from[0]).abs() + settings.line;
    line.height = (to[1] - from[1]).abs() + settings.line;
    line.paint(colour[0], colour[1], colour[2]);
}
