// The battle of a mission, once it is known who fights.

// Builds the battle: `request` is what the map of the campaign gives, `limits` how far the difficulty goes.
fn battle_plan(screen, limits, request) {
    let mission = mission_named(screen, request.mission);
    mission.battle.teams = battle_told(screen, mission.battle.teams);
    let plan = mission.battle;
    plan.mission = request.mission;
    let stage = screen.definitions("stages")[plan.stage];
    if "by_time" in stage {
        plan.stage = stage.by_time[request.time];
    }
    if "obstacles" in stage && mission.obstacles < stage.obstacles.len() {
        plan.obstacles = mission.obstacles;
    }
    plan.teams[0].commanders = battle_players(screen, limits, request, mission);
    if request.level > 0 {
        plan.teams[1] = battle_boosted(plan.teams[1], limits, request.level);
    }
    let number = screen.random(limits.draws);
    for team in 0..plan.teams.len() {
        if "waves" in plan.teams[team] {
            plan.teams[team].waves = battle_drawn(screen, plan.teams[team].waves, number);
        }
    }
    plan.wave_colours = battle_wave_colours(limits, request.level);
    battle_changed(screen, plan, limits)
}

// The battle once everything is known of it. It is the one of the mission.
fn battle_changed(screen, plan, limits) {
    plan
}

// The teams with everything that a mission may leave out of those who lead borgs.
fn battle_told(screen, teams) {
    let usual = screen.definitions("tables").usual_battle.commander;
    for team in 0..teams.len() {
        for position in 0..teams[team].commanders.len() {
            teams[team].commanders[position].fill_with(usual);
        }
    }
    teams
}

// The draws that decide of the colours of the waves at a level of difficulty.
fn battle_wave_colours(limits, level) {
    let draws = [];
    for draw in limits.wave_colours {
        if level >= draw.from_level {
            draws.push(#{ colours: draw.colours, one_in: draw.one_in });
        }
    }
    draws
}

// The waves with a borg instead of each group, the same number deciding for all those of a battle.
fn battle_drawn(screen, waves, number) {
    let groups = screen.definitions("groups");
    for track in 0..waves.len() {
        for step in 0..waves[track].len() {
            if "group" in waves[track][step] {
                let borgs = groups[waves[track][step].group].borgs;
                waves[track][step].remove("group");
                waves[track][step].borg = borgs[number % borgs.len()];
            }
        }
    }
    waves
}

// Who is there when the battle starts, for each team: the commanders, then the units that come at once.
// The first list of each team goes before the second ones.
fn battle_first_units(plan, most_units) {
    let teams = [];
    let tracks = 0;
    let count = 0;
    for team in plan.teams {
        let units = [];
        if "waves" in team {
            tracks = max(tracks, team.waves.len());
        }
        for commander in team.commanders {
            let known = if "commander" in commander { commander.commander };
            let port = if "port" in commander { commander.port };
            units.push(#{ commander: known, is_player: commander.is_player, port: port, squad: commander.squad });
        }
        count += units.len();
        teams.push(#{ units: units, special: 0 });
    }
    for track in 0..tracks {
        for team in 0..plan.teams.len() {
            if !("waves" in plan.teams[team]) || track >= plan.teams[team].waves.len() {
                continue;
            }
            for step in plan.teams[team].waves[track] {
                let ordinary = teams[team].units.len() - teams[team].special;
                let is_late = step.delay > 0 || step.wait > 0 || step.act == "repeat";
                if is_late || ordinary > step.most_units || teams[team].special > step.most_special {
                    break;
                }
                if step.act != "send" {
                    continue;
                }
                if count == most_units {
                    break;
                }
                let known = if "commander" in step { step.commander };
                teams[team].units.push(#{ commander: known, is_player: false, squad: [#{ borg: step.borg }] });
                teams[team].special += if step.is_special { 1 } else { 0 };
                count += 1;
            }
        }
    }
    teams.map(|team| team.units)
}

// The player, then the ally if there is one, then those who play with them.
fn battle_players(screen, limits, request, mission) {
    let players = mission.battle.teams[0].commanders;
    players[0].squad = request.squad.map(|unit| battle_member(unit));
    if request.ally == 0 {
        players.truncate(1);
    } else {
        players[1].commander = battle_commander(request.ally);
        players[1].skill = min(request.ally_skill + request.level, limits.skill);
        players[1].squad = request.ally_squad.map(|borg| #{ borg: borg });
    }
    if "partners" in request { battle_shared(players, request) } else { players }
}

// A borg of the player as the battle wants it. One that comes hurt has the hit points it was left with.
fn battle_member(unit) {
    let member = #{ borg: unit.borg, colour: unit.colour, level: unit.level };
    if "health" in unit {
        member.health = unit.health;
    }
    member
}

// Gives a view to each player: the first partner leads in the place of the ally, the others come beside.
// A partner may be a commander, and is nobody else otherwise.
fn battle_shared(players, request) {
    players[0] += #{ port: request.port, view: 0 };
    for (partner, index) in request.partners {
        let seat = index + 1;
        let own = #{ is_player: true, port: partner.port, view: seat, squad: partner.squad };
        if seat == players.len() {
            players.push(#{});
        }
        players[seat].remove("commander");
        players[seat] += own;
        if "commander" in partner {
            players[seat].commander = battle_commander(partner.commander);
        }
    }
    players
}

// Whether the player chooses the force, which has a name then.
fn battle_builds_force(screen, request) {
    if request.mode == "replay" {
        return true;
    }
    let campaign = screen.saved("campaign");
    campaign != () && campaign.builds_force
}

// A team of the machine, better when the level of difficulty is higher.
fn battle_boosted(team, limits, level) {
    for position in 0..team.commanders.len() {
        team.commanders[position].skill = min(team.commanders[position].skill + level, limits.skill);
        team.commanders[position].level = min(team.commanders[position].level + level, limits.level);
    }
    if !("waves" in team) {
        return team;
    }
    for track in 0..team.waves.len() {
        for step in 0..team.waves[track].len() {
            if team.waves[track][step].act == "send" {
                team.waves[track][step].skill = min(team.waves[track][step].skill + level, limits.skill);
                team.waves[track][step].level = min(team.waves[track][step].level + level, limits.level);
            }
        }
    }
    team
}
