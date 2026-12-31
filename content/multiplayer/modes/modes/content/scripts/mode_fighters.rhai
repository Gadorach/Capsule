// Who comes over the stage before a battle of a mode: a commander has its name.
// The first function takes the place of the one of the game.

fn players_fighters(screen, plan, names) {
    let opening = screen.definitions("tables").battle_opening;
    let places = opening.players;
    let fighters = [];
    for (one, team) in plan.teams {
        let side = if team == 0 { 1.0 } else { -1.0 };
        let is_crowd = team == 0 && one.commanders.len() >= screen.values.crowd.least;
        for (commander, ordinal) in one.commanders {
            let port = if "port" in commander { commander.port };
            let leader = if "commander" in commander { commander.commander };
            let disk = fighter_place(screen, places.disks[team], ordinal, is_crowd);
            let sign = fighter_place(screen, places.signs[team], ordinal, is_crowd);
            // The pictures of the commanders have their names on them.
            let picture = if port == () { commander_picture(screen, opening.campaign.pictures, leader, disk, side) };
            let words = if port != () {
                names[port]
            } else if leader != () && picture == () {
                screen.translate(screen.definitions("commanders")[leader].name).to_upper()
            };
            if picture != () {
                picture.place = sign;
            } else if words == () || port != () {
                let piece = if port == () { places.machine } else { places.sign_pieces[port] };
                picture = #{ piece: piece, look: 0, place: sign };
            }
            fighters.push(#{
                side: side,
                disk: #{ piece: places.disk_pieces[team], place: disk },
                picture: picture,
                squad: commander.squad,
                force_place: fighter_place(screen, places.forces[team], ordinal, is_crowd),
                name: if words != () { #{ words: words, place: fighter_place(screen, places.names[team], ordinal, is_crowd), team: team } },
            });
        }
    }
    fighters
}

// The place of one of those of a side, who stand one above the other when they are many players.
fn fighter_place(screen, places, ordinal, is_crowd) {
    if !is_crowd {
        return places[ordinal];
    }
    let shift = screen.values.crowd.shifts[ordinal];
    [places[0][0] + shift[0], places[0][1] + shift[1]]
}
