// Every commander of the battle with a whole force, those of the players having a name.
fn players_fighters(screen, plan, names) {
    let places = screen.definitions("tables").battle_opening.players;
    let fighters = [];
    for (one, team) in plan.teams {
        for (commander, ordinal) in one.commanders {
            let port = if "port" in commander { commander.port };
            fighters.push(#{
                side: if team == 0 { 1.0 } else { -1.0 },
                disk: #{ piece: places.disk_pieces[team], place: places.disks[team][ordinal] },
                picture: #{
                    piece: if port == () { places.machine } else { places.sign_pieces[port] },
                    look: 0,
                    place: places.signs[team][ordinal],
                },
                squad: commander.squad,
                force_place: places.forces[team][ordinal],
                name: if port != () { #{ words: names[port], place: places.names[team][ordinal], team: team } },
            });
        }
    }
    fighters
}
