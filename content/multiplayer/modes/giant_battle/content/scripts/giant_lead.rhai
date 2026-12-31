// What the giant battle has of its own while it goes on.

// Nobody stops the battle of players who are on several computers.
fn pressing_seat(screen) {
    for position in 0..screen.battle.seats.len() {
        let port = screen.battle.seats[position].port;
        if port != () && screen.port(port).name != "" {
            return;
        }
        if screen.battle.seats[position].is_player && battle_pad(screen, port).pressed("start") {
            return screen.battle.seats[position];
        }
    }
}

// The allies who are far away have a smaller frame, so that those of a whole team do not hide each other.
fn reticle_frame(screen, player, position, frame, root) {
    let shrink = this.settings.allies.shrink;
    let own = screen.battle.units[player].position;
    let place = screen.battle.units[position].position;
    let gap = hypot(hypot(place[0] - own[0], place[1] - own[1]), place[2] - own[2]);
    let share = min(max((gap - shrink.from) / (shrink.to - shrink.from), 0.0), 1.0);
    frame.size = 1.0 - share * (1.0 - shrink.least);
    this.reticle_place(frame, root[0], root[1]);
}
