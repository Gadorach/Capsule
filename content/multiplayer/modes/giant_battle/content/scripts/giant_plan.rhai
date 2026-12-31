// The giant battle as the game wants it. In these functions, `this` is the whole screen.

// Everybody has the energy of the rules, which each team puts together, and the forces come back until it is gone.
fn giant_plan(screen, places) {
    let battle = this.rules.battle;
    let rules = this.rules.rules;
    let chosen = this.setup.rules;
    let energy = rules.energy.choices[chosen.energy];
    let is_online = giant_is_shared(screen);
    let stage = screen.definitions("stages")[battle.stage];
    let bases = stage.extra.bases;
    let leaders = screen.definitions("tables").mode_tournament.bracket.commanders;
    let teams = [];
    for side in 0..2 {
        teams.push(#{ commanders: [], has_energy: true, energy: 0.0, outlives_squads: true });
    }
    for place in places {
        let commanders = teams[place.side].commanders.len();
        let starts = bases[place.side];
        let commander = #{
            squad: [],
            repeats: true,
            skill: rules.skill.choices[chosen.skill],
            start: #{ place: starts[commanders % starts.len()], keeps_to_stage: true },
        };
        if place.is_player || is_online {
            commander += #{ is_player: true, port: place.port, has_stand_in: true };
        }
        if place.is_player {
            commander.squad = this.giant_squad(screen, place.port, energy);
        } else {
            commander.commander = leaders.remove(screen.random(leaders.len()));
            commander.squad = commander_squad(screen, commander.commander, battle.dearest, energy * battle.slots, battle.level);
            commander.squad.truncate(battle.slots);
        }
        teams[place.side].energy += energy;
        teams[place.side].commanders.push(commander);
    }
    let plan = #{
        stage: battle.stage,
        teams: teams,
        ending: #{ time_out: "draw", time: rules.minutes.choices[chosen.minutes] * 60 * battle.ticks_by_second },
    };
    if "obstacles" in stage {
        plan.obstacles = screen.random(stage.obstacles.len());
    }
    plan
}

// The first borgs of the force of a player, or any of those the player owns.
fn giant_squad(screen, port, energy) {
    let slots = this.rules.battle.slots;
    let file = this.files[port];
    let force = this.setup.players[port].force;
    let units = if force < file.forces.len() {
        file.forces[force].units.extract(0, slots)
    } else {
        drawn_squad(screen, [file.owned], energy * slots, [1, 1], slots)
    };
    units.map(|unit| #{ borg: unit.borg, colour: unit.colour, level: unit.level })
}
