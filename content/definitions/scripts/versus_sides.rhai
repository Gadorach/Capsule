// The page of the versus where the players choose their side, then who plays with them.
// In these functions, `this` is the whole screen.
// The places of the first side are even, those of the other one odd, and the last two are under the first two.

fn sides_update(screen, values) {
    let page = values.sides;
    switch this.step {
        "arriving" => {
            this.pages.sides.is_there = true;
            this.jumps = false;
            this.step = "going";
        }
        "going" => {
            if this.arranges && this.room.frame > page.from {
                this.arranges = false;
                this.sides_arrange(screen, page);
            }
            let leaving = this.joined_who("cancel");
            if !leaving.is_empty() {
                this.sides_back(screen, values, leaving);
            } else if this.room.room_goes_to(page.frame) {
                this.jumps = true;
                this.page_opens("sides");
            }
        }
        "choosing" => {
            this.sides_move(page);
            this.sides_choose(screen, values);
        }
        "leaving" => if this.waited() {
            this.page_goes("sides", "rules");
        },
    }
}

// The players who go back leave the game.
fn sides_back(screen, values, leaving) {
    screen.sound(values.sounds.cancel);
    this.back = leaving;
    this.pages.sides.is_active = false;
    this.page_goes("sides", "joining");
}

// Gives a place to every player, the machine having those that are free.
fn sides_arrange(screen, page) {
    let is_joined = this.players.map(|player| player.kind == "joined");
    let keeps = this.setup.has_fought && this.setup.joined == is_joined;
    if !keeps {
        this.setup.closed = [false, false, false, false];
    }
    this.setup.joined = is_joined;
    let count = is_joined.filter(|one| one).len();
    let spots = screen.definitions("tables").versus_sides.rows;
    this.places = [(), (), (), ()];
    let next = 0;
    for player in 0..4 {
        if !is_joined[player] {
            continue;
        }
        let place = if keeps { this.setup.places[player] } else { next };
        next += if count == 2 { page.facing } else { 1 };
        let spot = spots[place].place;
        this.players[player].figure = #{ place: [spot[0], spot[1], page.depth], turns: [page.lean, 0.0] };
        this.sides_give(place, player);
    }
    for player in 0..4 {
        if !is_joined[player] {
            this.players[player].kind = if this.setup.closed[player] { "closed" } else { "computer" };
            this.sides_give(this.places.index_of(()), player);
        }
    }
}

fn sides_give(place, player) {
    this.places[place] = player;
    this.players[player].place = place;
    this.players[player].over = place;
}

// Moves the controllers, which cannot be over one another.
fn sides_move(page) {
    let spots = [];
    for player in 0..4 {
        if this.players[player].kind != "joined" {
            continue;
        }
        let port = this.ports[player];
        let across = if port.held("left") { -1.0 } else if port.held("right") { 1.0 } else { 0.0 };
        let up = if port.held("up") { 1.0 } else if port.held("down") { -1.0 } else { 0.0 };
        let length = max((across ** 2 + up ** 2).sqrt(), 1.0);
        let place = this.players[player].figure.place;
        spots.push(#{
            player: player,
            x: place[0] + page.speed * across / length + page.stick * port.stick_x,
            y: place[1] + page.speed * up / length + page.stick * port.stick_y,
        });
    }
    let round = 0;
    let is_moving = true;
    while is_moving && round < page.rounds {
        round += 1;
        let next = pushed_apart(spots, page);
        spots = next.spots;
        is_moving = next.is_moving;
    }
    for spot in spots {
        this.players[spot.player].figure.place[0] = spot.x;
        this.players[spot.player].figure.place[1] = spot.y;
        this.players[spot.player].over = (if spot.x >= 0.0 { 1 } else { 0 }) + if spot.y <= page.middle { 2 } else { 0 };
    }
}

// Keeps some spots in the room, then moves those that are too near away from each other.
fn pushed_apart(spots, page) {
    let moves = [];
    for index in 0..spots.len() {
        spots[index].x = min(max(spots[index].x, page.room[0]), page.room[2]);
        spots[index].y = min(max(spots[index].y, page.room[1]), page.room[3]);
        moves.push([0.0, 0.0]);
    }
    for first in 0..spots.len() {
        for second in first + 1..spots.len() {
            let x = spots[second].x - spots[first].x;
            let y = spots[second].y - spots[first].y;
            let wide = (page.size[0] - x.abs()) / 2.0;
            let high = (page.size[1] - y.abs()) / 2.0;
            if wide <= 0.0 || high <= 0.0 {
                continue;
            }
            let push = if high * x.abs() <= wide * y.abs() {
                [high * x.abs() / max(y.abs(), page.least), high]
            } else {
                [wide, wide * y.abs() / max(x.abs(), page.least)]
            };
            let ways = [if x < 0.0 { -1.0 } else { 1.0 }, if y < 0.0 { -1.0 } else { 1.0 }];
            for axis in 0..2 {
                moves[second][axis] += push[axis] * ways[axis];
                moves[first][axis] -= push[axis] * ways[axis];
            }
        }
    }
    let is_moving = false;
    for (move_by, index) in moves {
        spots[index].x += move_by[0];
        spots[index].y += move_by[1];
        is_moving = is_moving || move_by[0] > page.least || move_by[1] > page.least;
    }
    #{ spots: spots, is_moving: is_moving }
}

fn sides_choose(screen, values) {
    let sounds = values.sounds;
    let leaving = [];
    let goes_on = false;
    for player in 0..4 {
        if this.players[player].kind != "joined" {
            continue;
        }
        let port = this.ports[player];
        if port.pressed("cancel") {
            leaving.push(player);
        } else if port.pressed("confirm") {
            this.sides_take(screen, sounds, player);
        } else if port.pressed("extra") {
            this.sides_close(screen, sounds, this.players[player].over);
        } else if port.pressed("start") {
            goes_on = true;
        }
    }
    if !leaving.is_empty() {
        this.sides_back(screen, values, leaving);
    } else if goes_on {
        screen.sound(sounds.accept);
        this.page_accepts("sides");
        this.waits("leaving", values.sides.leaving);
    }
}

fn is_closed(place) {
    this.players[this.places[place]].kind == "closed"
}

// Exchanges the place of a player with the one it is over, a side never having only closed places.
fn sides_take(screen, sounds, player) {
    let from = this.players[player].place;
    let to = this.players[player].over;
    if from == to {
        return;
    }
    let partner = from ^ 2;
    if to != partner && this.is_closed(to) && this.is_closed(partner) {
        screen.sound(sounds.refuse);
        return;
    }
    this.sides_exchange(from, to);
    // Two players who are not together never face each other.
    let faced = to ^ 1;
    let count = this.players.filter(|one| one.kind == "joined").len();
    if count == 2 && this.players[this.places[faced]].kind == "joined" {
        this.sides_exchange(faced, faced ^ 2);
    }
    screen.sound(sounds.accept);
}

fn sides_exchange(from, to) {
    let first = this.places[from];
    let second = this.places[to];
    this.places[from] = second;
    this.places[to] = first;
    this.players[first].place = to;
    this.players[second].place = from;
}

// Opens or closes a place of the machine, unless nobody would be left on its side.
fn sides_close(screen, sounds, place) {
    let player = this.places[place];
    if this.players[player].kind == "closed" {
        this.players[player].kind = "computer";
    } else if this.players[player].kind == "computer" {
        if this.is_closed(place ^ 2) {
            screen.sound(sounds.refuse);
            return;
        }
        this.players[player].kind = "closed";
    } else {
        return;
    }
    screen.sound(sounds.accept);
}
