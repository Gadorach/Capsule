// The fighters come over the stage, then the battle starts.
// The arguments are what the map of the campaign knows of the battle.

fn start(screen) {
    let values = screen.values;
    let request = screen.arguments;
    for position in 0..request.squad.len() {
        request.squad[position].colour = colour_name(values.colours, request.squad[position].colour);
    }
    this.request = request;
    this.plan = battle_plan(screen, values.limits, request);
    this.opening = new_battle_opening(screen, #{
        stage: this.plan.stage,
        fighters: campaign_fighters(screen, this.plan, values.limits.units, request),
    });
}

fn update(screen) {
    if this.opening.opening_update(screen) {
        screen.fight(this.plan, screen.values.next, this.request);
    }
}

// The name of a colour that may be a number.
fn colour_name(names, colour) {
    if type_of(colour) == "string" { colour } else { names[colour] }
}

// Everybody who is there from the start: the players with a whole force, the others with a commander and a borg.
fn campaign_fighters(screen, plan, most_units, request) {
    let places = screen.definitions("tables").battle_opening.campaign;
    let has_name = battle_builds_force(screen, request);
    let fighters = [];
    for (units, team) in battle_first_units(plan, most_units) {
        let side = if team == 0 { 1.0 } else { -1.0 };
        for (unit, ordinal) in units {
            if ordinal >= places.teams[team].len() {
                break;
            }
            let place = places.teams[team][ordinal];
            let is_player = unit.is_player;
            let picture = commander_picture(screen, places.pictures, unit.commander, place, side);
            // A player who is a commander looks like one.
            let has_force = is_player && picture == ();
            let shift = places.force_shift;
            let name = if is_player && ordinal > 0 {
                let far = if has_force { places.name_shift } else { places.second_name_shift };
                #{ words: request.names[unit.port], place: [place[0] + far[0], place[1] + far[1]], team: team }
            } else if is_player && has_name {
                #{ words: request.name, place: place, team: team }
            };
            fighters.push(#{
                side: side,
                disk: #{ piece: if has_force { places.disks.player } else { places.disks.others[team] }, place: place },
                picture: picture,
                squad: if has_force { unit.squad } else { unit.squad.extract(0, 1) },
                force_place: if has_force { [place[0] + shift[0], place[1] + shift[1]] } else { place },
                name: name,
            });
        }
    }
    fighters
}
