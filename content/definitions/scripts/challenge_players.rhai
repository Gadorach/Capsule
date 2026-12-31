// The page that asks how many players there are, and the marks of the players once they are two.
// In the functions that change them, `this` is the whole of them.

fn new_challenge_players(layer, scene, tables, settings) {
    let cards = [];
    let rows = tables.challenge_players.rows;
    for number in 0..2 {
        let hold = card_hold(settings.ring, settings.ring.stay + settings.ring.step * number);
        let card = new_challenge_card(layer.held(hold), scene, settings.places, 0.0);
        for index in 0..settings.parts {
            let part = rows[number * settings.parts + index];
            if part.piece >= 0 {
                card.parts_put(part.piece, part.place);
            }
        }
        card.swing = 0.0;
        cards.push(card);
    }
    let marks = [];
    let last = layer.held(card_hold(settings.ring, settings.ring.stay + settings.ring.step));
    for mark in tables.challenge_marks.rows {
        let actor = put_plain(last, scene, if mark.piece < 0 { settings.marks.first } else { mark.piece }, mark.place);
        actor.visible = false;
        marks.push(actor);
    }
    #{
        cards: cards,
        ring: new_challenge_ring(layer, scene, tables.challenge_player_arrows.rows, settings.ring),
        settings: settings,
        marks: marks,
        // Players who have joined, how far their first mark is, and ticks since it is there.
        joined: (),
        growth: 0.0,
        tick: 0,
    }
}

// The controllers of the chosen card swing, and the other card is paler.
fn players_draw(page, is_pair, joined) {
    let settings = this.settings;
    let chosen = if is_pair { 1 } else { 0 };
    for number in 0..this.cards.len() {
        let is_chosen = number == chosen;
        this.cards[number].card_move(page, is_chosen, joined > 0, settings);
        this.cards[number].swing = if is_chosen { this.cards[number].swing + settings.swing.turn } else { 0.0 };
        let lean = settings.swing.width * this.cards[number].swing.to_radians().sin();
        for (part, index) in this.cards[number].parts {
            if index >= settings.swing.from {
                part.actor.turn_z = lean;
            }
        }
        let picture = this.cards[number].parts[0].actor;
        picture.opacity = this.cards[number].opacity * if is_chosen { 1.0 } else { settings.pale };
        let label = this.cards[number].parts[settings.lit].actor;
        label.look = if is_chosen { 1 } else { 0 };
    }
    let arrow = this.ring.actors[1];
    arrow.turn_z = if is_pair { settings.other_way } else { 0.0 };
    this.ring.ring_draw(page, chosen, settings.ways);
}

// When two players come, a mark tells that one of them chooses, and his number blinks.
// `ports` has the controller of each player who has joined, or nothing until it is known. The last two are shown.
fn marks_draw(is_pair, ports) {
    let settings = this.settings.marks;
    let joined = ports.len();
    if joined == this.joined {
        this.tick += 1;
    } else {
        this.joined = joined;
        this.tick = 0;
    }
    if !is_pair || joined == 0 {
        this.growth = 0.0;
    } else if joined > 1 {
        this.growth = settings.second;
    } else if this.growth < 1.0 {
        this.growth = min(this.growth + settings.growth, 1.0);
        if this.growth >= 1.0 {
            this.tick = 0;
        }
    }
    let is_there = is_pair && joined > 0;
    let is_lit = (this.tick & settings.blink) != 0;
    let plate = this.marks[0];
    plate.visible = is_there;
    plate.look = this.growth + if is_lit { 1.0 } else { 0.0 };
    let first = max(joined - 2, 0);
    for player in 0..2 {
        let mark = this.marks[player + 1];
        let port = if first + player < joined { ports[first + player] };
        mark.visible = is_there && port != ();
        if port != () {
            mark.piece = settings.first + port;
            mark.look = if is_lit && first + player == joined - 1 { 1 } else { 0 };
        }
    }
}
