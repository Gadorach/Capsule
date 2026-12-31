// Who is at each place of the giant battle, and what they bring.

fn new_giant_setup(screen, rules, first) {
    let chosen = #{};
    for name in rules.rules.keys() {
        chosen[name] = rules.rules[name].first;
    }
    let players = [];
    for port in 0..screen.ports {
        players.push(#{ is_in: false, is_new: false, owner: (), name: "", side: (), force: 0 });
    }
    #{ first: first, rules: chosen, players: players }
}

// Whether the players are on several computers, which tell their names.
fn giant_is_shared(screen) {
    for port in 0..screen.ports {
        if screen.port(port).name != "" {
            return true;
        }
    }
    false
}

fn giant_name(screen, port) {
    told_name(screen, mode_text(screen, "player", port + 1), port)
}

// The team that has the fewest players.
fn giant_side(setup) {
    let sides = [0, 0];
    for player in setup.players {
        if player.is_in {
            sides[player.side] += 1;
        }
    }
    if sides[1] < sides[0] { 1 } else { 0 }
}

// What a player brings: the forces of their save, all those of a computer sharing the one of its player.
fn giant_file(screen, port) {
    let number = if screen.port(port).name == "" { 0 } else { port };
    brought_file(screen, brought_campaign(screen, number))
}

// Who fights: the players at first, then the machine at the controllers that are left, until there are enough of them.
fn giant_places(screen, rules, setup) {
    let places = [];
    let sides = [0, 0];
    let free = [];
    for (player, port) in setup.players {
        if player.is_in {
            places.push(#{ port: port, side: player.side, is_player: true });
            sides[player.side] += 1;
        } else {
            free.push(port);
        }
    }
    let count = rules.rules.fighters.choices[setup.rules.fighters];
    // A team alone has nobody to fight.
    while !free.is_empty() && (places.len() < count || sides[0] == 0 || sides[1] == 0) {
        let side = if sides[1] < sides[0] { 1 } else { 0 };
        places.push(#{ port: free.shift(), side: side, is_player: false });
        sides[side] += 1;
    }
    places
}

// What is written of each place: the name, the force and the team.
fn giant_rows(screen, places) {
    let settings = screen.values.places;
    let rows = [];
    for place in places {
        if place.is_player {
            let forces = this.files[place.port].forces;
            let force = this.setup.players[place.port].force;
            let words = if force >= forces.len() {
                screen.translate(settings.random)
            } else if forces[force].name == "" {
                let words = screen.translate(settings.unnamed);
                words.replace("{0}", forces[force].number.to_string());
                words
            } else {
                forces[force].name
            };
            rows.push(#{ side: place.side, is_player: true, name: giant_name(screen, place.port), force: words });
        } else {
            rows.push(#{ side: place.side, is_player: false, name: screen.translate(settings.machine), force: "" });
        }
    }
    rows
}
